//! The `is` tests and the `defined` test.

use super::Interp;
use crate::ast::{Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::value::Value;
use crate::value::php::{self, BinOp};

impl Interp<'_> {
    pub(crate) fn eval_test(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let kind = node.kind();
        if kind == K::DefinedTest {
            return match node.node("node") {
                Some(n) => self.eval_defined(n, scope).map(Value::Bool),
                None => Ok(Value::Bool(false)),
            };
        }
        let Some(inner) = node.node("node") else {
            return Ok(Value::Null);
        };
        let first_arg = |this: &mut Self, scope: &mut Scope| -> Result<Value, Error> {
            match node.node("arguments").and_then(|a| a.node("0")) {
                Some(a) => this.eval(a, scope),
                None => Ok(Value::Null),
            }
        };
        match kind {
            K::TrueTest => {
                // `($tmp = ...) && $tmp instanceof Markup ? (string) $tmp : $tmp`
                let v = self.eval(inner, scope)?;
                Ok(match &v {
                    Value::Markup(m) => Value::str(m.content()),
                    _ => v,
                })
            }
            K::NullTest => Ok(Value::Bool(self.eval(inner, scope)?.is_null())),
            K::SameAsTrueTest | K::SameAsFalseTest => {
                let expected = kind == K::SameAsTrueTest;
                Ok(Value::Bool(
                    matches!(self.eval(inner, scope)?, Value::Bool(b) if b == expected),
                ))
            }
            K::EvenTest | K::OddTest => {
                let v = self.eval(inner, scope)?;
                let r = php::rem(&v, &Value::Int(2))
                    .map_err(|e| self.locate(e.into(), scope, node.line()))?;
                let zero = matches!(r, Value::Int(0));
                Ok(Value::Bool(if kind == K::EvenTest { zero } else { !zero }))
            }
            K::SameasTest => {
                let a = self.eval(inner, scope)?;
                let b = first_arg(self, scope)?;
                Ok(Value::Bool(php::strict_eq(&a, &b)))
            }
            K::DivisiblebyTest => {
                let a = self.eval(inner, scope)?;
                let b = first_arg(self, scope)?;
                let r = php::binary(&self.access(), BinOp::Mod, &a, &b)
                    .map_err(|e| self.locate(e.into(), scope, node.line()))?;
                Ok(Value::Bool(
                    php::loose_eq(&self.access(), &Value::Int(0), &r).map_err(Error::from)?,
                ))
            }
            K::ConstantTest => {
                let a = self.eval(inner, scope)?;
                let name = first_arg(self, scope)?;
                let object = match node.node("arguments").and_then(|a| a.node("1")) {
                    Some(o) => Some(self.eval(o, scope)?),
                    None => None,
                };
                let c = self.lookup_constant(&name, object.as_ref(), scope, node.line())?;
                Ok(Value::Bool(php::strict_eq(&a, &c)))
            }
            _ => {
                let v = self.eval(inner, scope)?;
                self.line = node.line();
                self.call_test_node(node, v, scope)
            }
        }
    }

    /// Constant lookup without error reporting (for the `constant()` function).
    pub fn lookup_constant_value(&self, name: &Value, object: Option<&Value>) -> Option<Value> {
        let name = php::to_php_string(&self.access(), name).ok()?;
        if let (Some(Value::Object(o)), "class") = (object, name.as_str()) {
            return Some(Value::str(o.type_name()));
        }
        let full = match object {
            Some(Value::Object(o)) => format!("{}::{name}", o.type_name()),
            _ => name,
        };
        self.env.constant(&full)
    }

    pub(crate) fn lookup_constant(
        &mut self,
        name: &Value,
        object: Option<&Value>,
        scope: &Scope,
        line: usize,
    ) -> Result<Value, Error> {
        let name = php::to_php_string(&self.access(), name).map_err(Error::from)?;
        let full = match object {
            Some(Value::Object(o)) => format!("{}::{name}", o.type_name()),
            _ => name,
        };
        match self.env.constant(&full) {
            Some(v) => Ok(v),
            None => {
                Err(self.runtime_error(scope, format!("Constant \"{full}\" is undefined."), line))
            }
        }
    }

    /// The compiled form of a node flagged with `enableDefinedTest()`.
    pub(crate) fn eval_defined(&mut self, node: &Node, scope: &mut Scope) -> Result<bool, Error> {
        match node.kind() {
            K::ContextVariable => {
                let name = node.name_attr().unwrap_or_default();
                Ok(matches!(name, "_self" | "_context" | "_charset")
                    || node.flag("always_defined")
                    || scope.ctx.get_str(name).is_some())
            }
            K::GetAttrExpression => Ok(matches!(
                self.eval_get_attr(node, scope, true)?,
                Some(Value::Bool(true))
            )),
            K::BlockReferenceExpression => {
                let Some(n) = node.node("name") else {
                    return Ok(false);
                };
                let name = self.eval(n, scope)?;
                let name = php::to_php_string(&self.access(), &name).map_err(Error::from)?;
                self.has_block(&name, node, scope)
            }
            K::MacroReferenceExpression => self.eval_macro_defined(node, scope),
            K::ArrayExpression | K::ConstantExpression => Ok(true),
            K::FunctionExpression => {
                let name = node.name_attr().unwrap_or_default();
                if name == "constant" {
                    // `constant(name, object, true)`: the check-defined mode.
                    let args = self.eval_args(node.node("arguments"), scope)?;
                    let mut vals = args.into_iter().map(|a| match a {
                        crate::runtime::Arg::Pos(v) | crate::runtime::Arg::Named(_, v) => v,
                    });
                    let (Some(c), obj) = (vals.next(), vals.next()) else {
                        return Ok(false);
                    };
                    return Ok(self.lookup_constant_value(&c, obj.as_ref()).is_some());
                }
                Ok(self.env.function(name).is_some())
            }
            _ => Ok(true),
        }
    }
}
