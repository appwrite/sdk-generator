//! `CoreExtension::getAttribute()` and the attribute-access nodes.

use super::Interp;
use super::lower::{self, Lowered};
use crate::ast::{Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::value::php;
use crate::value::{Key, Value};

fn is_property_error(e: &Error) -> bool {
    matches!(
        e.security_detail(),
        Some(crate::error::SecurityDetail::Property { .. })
    )
}

/// Looks `item` up in `a` as `getAttribute()` does for arrays. `None`: the item is not a
/// scalar key (take the generic path); `Some(None)`: a key that is missing.
fn array_lookup<'a>(
    a: &'a crate::value::Array,
    item: &Value,
    key: Option<&Key>,
    hash: Option<u64>,
) -> Option<Option<&'a Value>> {
    if let (Some(key), Some(hash)) = (key, hash) {
        return Some(a.get_hashed(key, hash));
    }
    Some(match item {
        Value::Str(s) => a.get_str(s),
        Value::Markup(m) => a.get_str(m.content()),
        Value::Int(i) => a.get(&Key::Int(*i)),
        Value::Bool(b) => a.get(&Key::Int(i64::from(*b))),
        _ => return None,
    })
}

impl Interp<'_> {
    /// Evaluates a `GetAttrExpression`. `None` means the null-safe chain was short-circuited.
    pub(crate) fn eval_get_attr(
        &mut self,
        node: &Node,
        scope: &mut Scope,
        defined: bool,
    ) -> Result<Option<Value>, Error> {
        self.eval_get_attr_ex(node, scope, defined, false)
    }

    fn eval_get_attr_ex(
        &mut self,
        node: &Node,
        scope: &mut Scope,
        defined: bool,
        inherited_ignore: bool,
    ) -> Result<Option<Value>, Error> {
        let Lowered::Attr(info) = &lower::meta(node, self.env).op else {
            return Ok(Some(Value::Null));
        };
        let ignore = inherited_ignore || info.ignore;
        // Borrowing fast path: a variable or attribute chain over arrays, indexed by a constant
        // or another such chain, resolves without cloning the container.
        if !info.has_args
            && info.call != "method"
            && let Some(inner) = node.node("node")
            && let Some(attr_node) = node.node("attribute")
            && let Some(Value::Array(a)) = self.peek(inner, scope)
            && let Some(item) = match &info.item {
                Some((v, _)) => Some(v),
                None => self.peek(attr_node, scope),
            }
            && let Some(found) = array_lookup(
                a,
                item,
                info.item
                    .as_ref()
                    .and_then(|(_, key)| key.as_ref())
                    .filter(|key| matches!(key, Key::Str(_))),
                info.item_hash,
            )
        {
            match found {
                Some(v) => {
                    return Ok(Some(if defined {
                        Value::Bool(true)
                    } else {
                        v.clone()
                    }));
                }
                None if defined || ignore || !self.env.options().strict_variables => {
                    return Ok(Some(if defined {
                        Value::Bool(false)
                    } else {
                        Value::Null
                    }));
                }
                None => {}
            }
        }
        let (Some(inner), Some(attr_node)) = (node.node("node"), node.node("attribute")) else {
            return Ok(Some(Value::Null));
        };
        let object = match inner.kind() {
            K::GetAttrExpression => match self.eval_get_attr_ex(inner, scope, false, ignore)? {
                Some(v) => v,
                None => return Ok(None),
            },
            K::ContextVariable => {
                let m = lower::meta(inner, self.env);
                match &m.op {
                    Lowered::Name {
                        key,
                        kind,
                        always_defined,
                        ignore: i,
                    } if !m.defined_test => self.eval_name_lowered(
                        inner,
                        scope,
                        key,
                        *kind,
                        *always_defined || *i || ignore,
                    )?,
                    _ => self.eval(inner, scope)?,
                }
            }
            _ => self.eval(inner, scope)?,
        };
        if info.null_safe && object.is_null() {
            return Ok(None);
        }
        let item = match &info.item {
            Some((v, key)) => {
                if info.call != "method"
                    && !info.has_args
                    && let (Value::Array(a), Some(key)) = (&object, key)
                    && let Some(v) = a.get(key)
                {
                    return Ok(Some(if defined {
                        Value::Bool(true)
                    } else {
                        v.clone()
                    }));
                }
                v.clone()
            }
            None => self.eval(attr_node, scope)?,
        };
        let mut args = Vec::new();
        let mut named = Vec::new();
        if info.has_args
            && let Some(a) = node.node("arguments")
            && let Value::Array(arr) = self.eval(a, scope)?
        {
            for (k, v) in arr.iter() {
                match k {
                    Key::Str(name) => named.push((name.to_string(), v.clone())),
                    Key::Int(_) => args.push(v.clone()),
                }
            }
        }
        if !named.is_empty() {
            args = self.bind_named_method_args(&object, &item, args, named, scope, node.line())?;
        }
        self.line = node.line();
        let r = self.get_attribute(
            &object,
            &item,
            &args,
            &info.call,
            defined,
            ignore,
            scope,
            node.line(),
        )?;
        Ok(Some(r))
    }

    /// PHP's `$object->$method(...$args)` with string keys: named arguments are bound to the
    /// parameter names the object reports for the method that will be called.
    fn bind_named_method_args(
        &mut self,
        object: &Value,
        item: &Value,
        mut args: Vec<Value>,
        named: Vec<(String, Value)>,
        scope: &Scope,
        line: usize,
    ) -> Result<Vec<Value>, Error> {
        let (Value::Object(obj), Value::Str(item)) = (object, item) else {
            args.extend(named.into_iter().map(|(_, v)| v));
            return Ok(args);
        };
        let acc = self.access();
        let method = [
            item.to_string(),
            format!("get{item}"),
            format!("is{item}"),
            format!("has{item}"),
        ]
        .into_iter()
        .find(|m| acc.has_method(&**obj, m));
        let params = method.and_then(|m| obj.method_params(&m));
        let Some(params) = params else {
            args.extend(named.into_iter().map(|(_, v)| v));
            return Ok(args);
        };
        for (name, value) in named {
            let Some(pos) = params.iter().position(|p| *p == name) else {
                let e = Error::runtime(format!("Unknown named parameter ${name}"));
                return Err(self.locate(e, scope, line));
            };
            if args.len() <= pos {
                args.resize(pos + 1, Value::Null);
            }
            args[pos] = value;
        }
        Ok(args)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn get_attribute(
        &mut self,
        object: &Value,
        item: &Value,
        args: &[Value],
        call: &str,
        defined: bool,
        ignore: bool,
        scope: &Scope,
        line: usize,
    ) -> Result<Value, Error> {
        // Array offsets (the common case) need neither the access policy nor the item's string.
        if call != "method"
            && let Value::Array(a) = object
            && let Some(found) = array_lookup(a, item, None, None)
        {
            if let Some(v) = found {
                return Ok(if defined {
                    Value::Bool(true)
                } else {
                    v.clone()
                });
            }
            // A missing array key: `defined` is false, a quiet access is null.
            if defined || ignore || !self.env.options().strict_variables {
                return Ok(if defined {
                    Value::Bool(false)
                } else {
                    Value::Null
                });
            }
        }
        let strict = self.env.options().strict_variables;
        let quiet = ignore || !strict;
        let acc = self.access();
        let item_str = php::to_php_string(&acc, item).map_err(Error::from)?;
        let fail = |this: &Self, msg: String| -> Result<Value, Error> {
            Err(this.runtime_error(scope, msg, line))
        };
        let miss = |this: &Self, msg: String| -> Result<Value, Error> {
            if defined {
                Ok(Value::Bool(false))
            } else if quiet {
                Ok(Value::Null)
            } else {
                fail(this, msg)
            }
        };
        let need_msg = !defined && !quiet;
        let sandboxed = self.is_sandboxed();
        let mut property_error: Option<Error> = None;
        let located = |this: &Self, mut e: Error| -> Error {
            e.set_source(Some(&scope.tpl.source));
            e.set_template_line(Some(line));
            let _ = this;
            e
        };
        // A rejected property read may still fall back to an allowed method. Check before any
        // ArrayAccess probe so denied offsets never reach host code.
        let mut method_check_only = false;
        if sandboxed
            && call != "method"
            && let Value::Object(o) = object
            && let Err(e) = acc.check_property_allowed(&**o, &item_str)
        {
            if !is_property_error(&e) {
                return Err(located(self, e));
            }
            property_error = Some(e);
            method_check_only = true;
        }
        if call != "method" && !method_check_only {
            let array_item = match item {
                Value::Bool(b) => Value::Int(i64::from(*b)),
                Value::Float(f) => Value::Int(php::float_to_int(*f)),
                other => other.clone(),
            };
            match object {
                Value::Array(a) => {
                    // `array_key_exists($arrayItem = (string) $arrayItem, $object)`
                    let key = match &array_item {
                        Value::Object(_) => Some(Key::from_str_normalized(&item_str)),
                        other => Key::from_value(other),
                    };
                    if let Some(v) = key.as_ref().and_then(|k| a.get(k)) {
                        return Ok(if defined {
                            Value::Bool(true)
                        } else {
                            v.clone()
                        });
                    }
                }
                Value::Object(o) => {
                    if let Some(Some(v)) = acc.offset(&**o, &array_item) {
                        return Ok(if defined { Value::Bool(true) } else { v });
                    }
                }
                _ => {}
            }
            let is_object = matches!(object, Value::Object(_) | Value::Markup(_));
            if call == "array" || !is_object {
                if !need_msg {
                    return miss(self, String::new());
                }
                let a_item = php::to_php_string(&acc, &array_item).unwrap_or_default();
                let msg = match object {
                    Value::Object(o) if acc.offset(&**o, &array_item).is_some() => {
                        format!(
                            "Key \"{a_item}\" does not exist in ArrayAccess-able object of class \"{}\".",
                            o.type_name()
                        )
                    }
                    Value::Object(o) => format!(
                        "Impossible to access a key \"{item_str}\" on an object of class \"{}\" that does not implement ArrayAccess interface.",
                        o.type_name()
                    ),
                    Value::Markup(_) => format!(
                        "Impossible to access a key \"{item_str}\" on an object of class \"Twig\\Markup\" that does not implement ArrayAccess interface."
                    ),
                    Value::Array(a) if a.is_empty() => {
                        format!("Key \"{a_item}\" does not exist as the sequence/mapping is empty.")
                    }
                    Value::Array(a) => {
                        let keys: Vec<String> = a.keys().map(ToString::to_string).collect();
                        format!(
                            "Key \"{a_item}\" for sequence/mapping with keys \"{}\" does not exist.",
                            keys.join(", ")
                        )
                    }
                    Value::Null if call == "array" => {
                        format!("Impossible to access a key (\"{item_str}\") on a null variable.")
                    }
                    other if call == "array" => format!(
                        "Impossible to access a key (\"{item_str}\") on a {} variable (\"{}\").",
                        other.type_name(),
                        php::to_php_string(&acc, other).unwrap_or_default()
                    ),
                    Value::Null => {
                        format!(
                            "Impossible to access an attribute (\"{item_str}\") on a null variable."
                        )
                    }
                    other => format!(
                        "Impossible to access an attribute (\"{item_str}\") on a {} variable (\"{}\").",
                        other.type_name(),
                        php::to_php_string(&acc, other).unwrap_or_default()
                    ),
                };
                return miss(self, msg);
            }
        }
        let obj = match object {
            Value::Object(o) => o.clone(),
            other => {
                if !need_msg {
                    return miss(self, String::new());
                }
                let msg = match other {
                    Value::Null => format!(
                        "Impossible to invoke a method (\"{item_str}\") on a null variable."
                    ),
                    Value::Array(_) => format!(
                        "Impossible to invoke a method (\"{item_str}\") on a sequence/mapping."
                    ),
                    o => format!(
                        "Impossible to invoke a method (\"{item_str}\") on a {} variable (\"{}\").",
                        o.type_name(),
                        php::to_php_string(&acc, o).unwrap_or_default()
                    ),
                };
                return miss(self, msg);
            }
        };
        if call != "method" && !method_check_only {
            // `defined` only probes, so `??` reads a property once.
            let found = if defined {
                acc.has_property(&*obj, &item_str)
                    .map(|has| has.then_some(Value::Bool(true)))
            } else {
                acc.property(&*obj, &item_str)
            };
            if let Some(v) = found.map_err(|e| self.locate(e, scope, line))? {
                return Ok(v);
            }
        }
        let candidates = [
            item_str.clone(),
            format!("get{item_str}"),
            format!("is{item_str}"),
            format!("has{item_str}"),
        ];
        // PHP falls back to `__call()` only after the four method spellings.
        let found = candidates
            .iter()
            .find(|m| acc.has_method(&*obj, m))
            .cloned()
            .or_else(|| obj.has_call_magic().then(|| item_str.to_string()));
        let Some(method) = found.as_ref() else {
            if !defined && let Some(e) = property_error {
                return Err(located(self, e));
            }
            if !need_msg {
                return miss(self, String::new());
            }
            let class = obj.type_name().to_owned();
            return miss(
                self,
                format!(
                    "Neither the property \"{item_str}\" nor one of the methods \"{item_str}()\", \"get{item_str}()\", \"is{item_str}()\", \"has{item_str}()\" or \"__call()\" exist and have public access in class \"{class}\"."
                ),
            );
        };
        if sandboxed && let Err(e) = acc.check_method_allowed(&*obj, method) {
            if defined {
                return Ok(Value::Bool(false));
            }
            return Err(located(self, property_error.unwrap_or(e)));
        }
        if defined {
            return Ok(Value::Bool(true));
        }
        match acc.call_method(&*obj, method, args) {
            Ok(Some(v)) => Ok(v),
            Ok(None) => Ok(Value::Null),
            Err(e)
                if e.is_bad_method_call() && obj.is_magic_call(method) && (ignore || !strict) =>
            {
                Ok(Value::Null)
            }
            Err(e) => Err(self.locate(e, scope, line)),
        }
    }
}
