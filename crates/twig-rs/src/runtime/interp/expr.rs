//! Expression nodes.

use super::Interp;
use super::lower::{self, Lowered, NameKind};
use crate::ast::{Attr, Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::closure::Closure;
use crate::runtime::scope::Scope;
use crate::value::php;
use crate::value::{Array, Key, Value};
use std::sync::Arc;

pub(crate) use super::lower::const_value as attr_value;

impl Interp<'_> {
    pub(crate) fn eval(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let meta = lower::meta(node, self.env);
        if meta.defined_test {
            return self.eval_defined(node, scope).map(Value::Bool);
        }
        match &meta.op {
            Lowered::Const(v) => return Ok(v.clone()),
            Lowered::Name {
                key,
                kind,
                always_defined,
                ignore,
            } => {
                return self.eval_name_lowered(node, scope, key, *kind, *always_defined || *ignore);
            }
            Lowered::Plain
            | Lowered::Print(_)
            | Lowered::Attr(_)
            | Lowered::Call(_)
            | Lowered::For(_)
            | Lowered::Arrow(_)
            | Lowered::Macro(_)
            | Lowered::MacroRef(_)
            | Lowered::Set(_) => {}
            Lowered::ConstArray(cell) => {
                if let Some(v) = cell.get() {
                    return Ok(v.clone());
                }
                let v = self.eval_array(node, scope)?;
                return Ok(cell.get_or_init(|| v).clone());
            }
        }
        let kind = node.kind();
        match kind {
            K::ConstantExpression => Ok(node.attr("value").map_or(Value::Null, attr_value)),
            K::EmptyExpression => Ok(Value::Null),
            K::ContextVariable => self.eval_name(node, scope, false),
            K::LocalVariable | K::MacroVariable => {
                let name = match node.attr("name") {
                    Some(Attr::Str(s)) => s.clone(),
                    Some(Attr::Int(i)) => i.to_string(),
                    _ => String::new(),
                };
                Ok(scope.locals.get(&name).cloned().unwrap_or(Value::Null))
            }
            K::CoalescedValueExpression => {
                let Some(Attr::Str(variable)) = node.attr("_var") else {
                    return Ok(Value::Null);
                };
                match node.node("value") {
                    Some(value) => {
                        let v = self.eval(value, scope)?;
                        scope.locals.insert(variable.clone(), v.clone());
                        Ok(v)
                    }
                    None => Ok(scope.locals.remove(variable).unwrap_or(Value::Null)),
                }
            }
            K::ArrayExpression => self.eval_array(node, scope),
            K::ConditionalTernary => {
                let (Some(t), Some(l), Some(r)) =
                    (node.node("test"), node.node("left"), node.node("right"))
                else {
                    return Ok(Value::Null);
                };
                let c = self.eval(t, scope)?;
                if php::truthy(&c) {
                    self.eval(l, scope)
                } else {
                    self.eval(r, scope)
                }
            }
            K::GetAttrExpression => Ok(self
                .eval_get_attr(node, scope, false)?
                .unwrap_or(Value::Null)),
            K::ArrowFunctionExpression => self.eval_arrow(node, scope),
            K::FilterExpression | K::EscapeFilter | K::RawFilter => self.eval_filter(node, scope),
            K::DefaultFilter => match node.node("node") {
                Some(inner) => self.eval(inner, scope),
                None => Ok(Value::Null),
            },
            K::FunctionExpression
            | K::RenderSandboxedFunction
            | K::EnumCasesFunction
            | K::EnumFunction => self.eval_function(node, scope),
            k if k.is_test() => self.eval_test(node, scope),
            k if k.is_unary() => self.eval_unary(node, scope),
            k if k.is_binary() => self.eval_binary(node, scope),
            K::BlockReferenceExpression => self.eval_block_reference(node, scope),
            K::ParentExpression => {
                let name = node.name_attr().unwrap_or_default().to_owned();
                self.line = node.line();
                self.display_parent_block(&name, scope)
            }
            K::MacroReferenceExpression => self.eval_macro_call(node, scope),
            K::CaptureNode => self.eval_capture(node, scope),
            K::ListExpression | K::AssignContextVariable | K::AssignMacroVariable => Err(
                Error::not_implemented(format!("expression {}", kind.php_name())),
            ),
            other => Err(Error::not_implemented(format!(
                "expression {}",
                other.php_name()
            ))),
        }
    }

    fn eval_capture(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let Some(body) = node.node("body") else {
            return Ok(Value::str(""));
        };
        let ((), text) = self.capture(|this| this.exec(body, scope))?;
        if node.flag("raw") || text.is_empty() {
            return Ok(Value::from(text));
        }
        Ok(Value::Markup(Arc::new(crate::value::Markup::new(text))))
    }

    pub(super) fn eval_name_lowered(
        &mut self,
        node: &Node,
        scope: &Scope,
        key: &Key,
        kind: NameKind,
        quiet: bool,
    ) -> Result<Value, Error> {
        match kind {
            NameKind::Plain => {}
            NameKind::SelfName => return Ok(Value::str(scope.tpl.name())),
            NameKind::Context => return Ok(Value::Array(scope.ctx.clone())),
            NameKind::Charset => return Ok(Value::str(&self.env.options().charset)),
        }
        if let Some(v) = scope.ctx.get(key) {
            return Ok(v.clone());
        }
        if quiet || !self.env.options().strict_variables {
            return Ok(Value::Null);
        }
        Err(self.runtime_error(
            scope,
            format!("Variable \"{key}\" does not exist."),
            node.line(),
        ))
    }

    /// `NameExpression::compile()`. `ignore` is the inherited `ignore_strict_check`.
    pub(crate) fn eval_name(
        &mut self,
        node: &Node,
        scope: &Scope,
        ignore: bool,
    ) -> Result<Value, Error> {
        let name = node.name_attr().unwrap_or_default();
        match name {
            "_self" => return Ok(Value::str(scope.tpl.name())),
            "_context" => return Ok(Value::Array(scope.ctx.clone())),
            "_charset" => return Ok(Value::str(&self.env.options().charset)),
            _ => {}
        }
        if let Some(v) = scope.ctx.get_str(name) {
            return Ok(v.clone());
        }
        if node.flag("always_defined")
            || ignore
            || node.flag("ignore_strict_check")
            || !self.env.options().strict_variables
        {
            return Ok(Value::Null);
        }
        Err(self.runtime_error(
            scope,
            format!("Variable \"{name}\" does not exist."),
            node.line(),
        ))
    }

    fn eval_array(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let items = node.children();
        let mut out = Array::with_capacity(items.len() / 2);
        let mut is_seq = true;
        let mut i = 0;
        while i + 1 < items.len() {
            let (key, value) = (&items[i].1, &items[i + 1].1);
            let idx = i / 2;
            let const_key = match key.kind() {
                K::ConstantExpression => key.attr("value").map(attr_value),
                K::LocalVariable | K::MacroVariable => key.attr("name").map(attr_value),
                _ => None,
            };
            let matches_idx = matches!(&const_key, Some(Value::Int(n)) if *n == idx as i64);
            if !matches_idx {
                is_seq = false;
            }
            if value.kind() == K::EmptyExpression {
                return Err(Error::syntax(
                    "Empty array elements are only allowed in destructuring assignments.",
                )
                .at_line(value.line())
                .in_source(&scope.tpl.source));
            }
            if value.kind() == K::SpreadUnary {
                let inner = match value.node("node") {
                    Some(n) => self.eval(n, scope)?,
                    None => Value::Null,
                };
                self.spread_into(&mut out, &inner, scope, value.line())?;
            } else {
                let v = self.eval(value, scope)?;
                if is_seq {
                    out.push(v);
                } else {
                    let k = match const_key {
                        Some(k) => k,
                        None => {
                            let kv = self.eval(key, scope)?;
                            Value::from(
                                php::to_php_string(&self.access(), &kv).map_err(Error::from)?,
                            )
                        }
                    };
                    let Some(k) = Key::from_value(&k) else {
                        return Err(self.runtime_error(scope, "Illegal offset type", key.line()));
                    };
                    out.insert(k, v);
                }
            }
            i += 2;
        }
        if out.depth() >= self.limits.max_value_depth {
            return Err(self.runtime_error(
                scope,
                format!(
                    "Arrays cannot be nested more than {} levels deep.",
                    self.limits.max_value_depth
                ),
                node.line(),
            ));
        }
        Ok(Value::array(out))
    }

    pub(crate) fn spread_into(
        &mut self,
        out: &mut Array,
        v: &Value,
        scope: &Scope,
        line: usize,
    ) -> Result<(), Error> {
        let pairs: Vec<(Value, Value)> = match v {
            Value::Array(a) => a.iter().map(|(k, v)| (k.to_value(), v.clone())).collect(),
            Value::Object(o) => match self.access().iterate(&**o) {
                Some(p) => p,
                None => {
                    return Err(self.runtime_error(
                        scope,
                        "Only arrays and Traversables can be unpacked",
                        line,
                    ));
                }
            },
            _ => {
                return Err(self.runtime_error(
                    scope,
                    "Only arrays and Traversables can be unpacked",
                    line,
                ));
            }
        };
        for (k, val) in pairs {
            match k {
                Value::Int(_) => out.push(val),
                other => {
                    if let Some(k) = Key::from_value(&other) {
                        out.insert(k, val);
                    }
                }
            }
        }
        Ok(())
    }

    fn eval_arrow(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let Lowered::Arrow(def) = &lower::meta(node, self.env).op else {
            return Ok(Value::Null);
        };
        Ok(Value::Object(Arc::new(Closure::new(
            def.clone(),
            scope.ctx.clone(),
            scope.tpl.clone(),
            scope.blocks.clone(),
            scope.macros.clone(),
        ))))
    }
}
