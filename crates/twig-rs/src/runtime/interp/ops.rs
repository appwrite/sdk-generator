//! Unary and binary operators.

use super::Interp;
use crate::ast::{Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::value::Value;
use crate::value::php::{self, BinOp};

fn bin_op(kind: K) -> Option<BinOp> {
    Some(match kind {
        K::AddBinary => BinOp::Add,
        K::SubBinary => BinOp::Sub,
        K::MulBinary => BinOp::Mul,
        K::DivBinary => BinOp::Div,
        K::FloorDivBinary => BinOp::FloorDiv,
        K::ModBinary => BinOp::Mod,
        K::PowerBinary => BinOp::Pow,
        K::ConcatBinary => BinOp::Concat,
        K::EqualBinary => BinOp::Eq,
        K::NotEqualBinary => BinOp::Ne,
        K::LessBinary => BinOp::Lt,
        K::GreaterBinary => BinOp::Gt,
        K::LessEqualBinary => BinOp::Le,
        K::GreaterEqualBinary => BinOp::Ge,
        K::SpaceshipBinary => BinOp::Spaceship,
        K::SameAsBinary => BinOp::Same,
        K::NotSameAsBinary => BinOp::NotSame,
        K::BitwiseAndBinary => BinOp::BitAnd,
        K::BitwiseOrBinary => BinOp::BitOr,
        K::BitwiseXorBinary => BinOp::BitXor,
        K::InBinary => BinOp::In,
        K::NotInBinary => BinOp::NotIn,
        K::StartsWithBinary => BinOp::StartsWith,
        K::EndsWithBinary => BinOp::EndsWith,
        _ => return None,
    })
}

impl Interp<'_> {
    pub(crate) fn eval_unary(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let Some(inner) = node.node("node") else {
            return Ok(Value::Null);
        };
        let v = self.eval(inner, scope)?;
        match node.kind() {
            K::NotUnary => Ok(Value::Bool(!php::truthy(&v))),
            K::NegUnary => php::neg(&v).map_err(|e| self.locate(e.into(), scope, node.line())),
            K::PosUnary => php::pos(&v).map_err(|e| self.locate(e.into(), scope, node.line())),
            K::StringCastUnary => Ok(Value::from(
                php::to_php_string(&self.access(), &v).map_err(Error::from)?,
            )),
            K::SpreadUnary => Ok(v),
            _ => Err(Error::not_implemented("unary operator")),
        }
    }

    pub(crate) fn eval_binary(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let kind = node.kind();
        let (Some(l), Some(r)) = (node.node("left"), node.node("right")) else {
            return Err(Error::not_implemented("binary operator without operands"));
        };
        match kind {
            // The compiled PHP is `(-$a ** $b)`, and `**` binds tighter than unary `-`/`+` in PHP.
            K::PowerBinary
                if matches!(l.kind(), K::NegUnary | K::PosUnary) && !l.flag("with_parentheses") =>
            {
                let Some(inner) = l.node("node") else {
                    return Ok(Value::Null);
                };
                let base = self.eval(inner, scope)?;
                let exp = self.eval(r, scope)?;
                let line = node.line();
                let power = php::binary(&self.access(), php::BinOp::Pow, &base, &exp)
                    .map_err(|e| self.locate(e.into(), scope, line))?;
                let signed = if l.kind() == K::NegUnary {
                    php::neg(&power)
                } else {
                    php::pos(&power)
                };
                return signed.map_err(|e| self.locate(e.into(), scope, line));
            }
            K::AndBinary => {
                let a = self.eval(l, scope)?;
                if !php::truthy(&a) {
                    return Ok(Value::Bool(false));
                }
                let b = self.eval(r, scope)?;
                return Ok(Value::Bool(php::truthy(&b)));
            }
            K::OrBinary => {
                let a = self.eval(l, scope)?;
                if php::truthy(&a) {
                    return Ok(Value::Bool(true));
                }
                let b = self.eval(r, scope)?;
                return Ok(Value::Bool(php::truthy(&b)));
            }
            K::XorBinary => {
                let a = self.eval(l, scope)?;
                let b = self.eval(r, scope)?;
                return Ok(Value::Bool(php::truthy(&a) != php::truthy(&b)));
            }
            K::ElvisBinary | K::NullCoalesceBinary => {
                let Some(test) = node.node("test") else {
                    return self.eval(l, scope);
                };
                let t = self.eval(test, scope)?;
                return if php::truthy(&t) {
                    self.eval(l, scope)
                } else {
                    self.eval(r, scope)
                };
            }
            K::RangeBinary => {
                let a = self.eval(l, scope)?;
                let b = self.eval(r, scope)?;
                let max = self.env.limits().max_range_elements;
                return crate::ext::core::functions::range::range_limited(
                    &a,
                    &b,
                    &Value::Int(1),
                    max,
                )
                .map_err(|e| self.locate(e, scope, node.line()));
            }
            K::MatchesBinary => {
                let subject = self.eval(l, scope)?;
                let pattern = self.eval(r, scope)?;
                self.line = node.line();
                let acc = self.access();
                let (p, sub) = (
                    php::to_php_string(&acc, &pattern).map_err(Error::from)?,
                    php::to_php_string(&acc, &subject).map_err(Error::from)?,
                );
                if subject.is_invalid_utf8() && crate::runtime::pcre::has_utf8_flag(&p) {
                    let e = Error::runtime(format!(
                        "Regexp \"{p}\" passed to \"matches\" failed: Malformed UTF-8 characters, possibly incorrectly encoded."
                    ));
                    return Err(self.locate(e, scope, node.line()));
                }
                return crate::runtime::pcre::matches(
                    &p,
                    &sub,
                    self.env.limits().max_regex_backtracks,
                )
                .map(|b| Value::Int(i64::from(b)))
                .map_err(|e| self.locate(e, scope, node.line()));
            }
            K::HasSomeBinary | K::HasEveryBinary => {
                let subject = self.eval(l, scope)?;
                let f = self.eval(r, scope)?;
                self.line = node.line();
                return self.has_some_every(
                    kind == K::HasSomeBinary,
                    &subject,
                    &f,
                    node.line(),
                    scope,
                );
            }
            K::SetBinary | K::SequenceDestructuringSetBinary | K::ObjectDestructuringSetBinary => {
                return self.eval_assignment(node, l, r, scope);
            }
            _ => {}
        }
        let a = self.eval(l, scope)?;
        let b = self.eval(r, scope)?;
        let Some(op) = bin_op(kind) else {
            return Err(Error::not_implemented(format!(
                "operator {}",
                kind.php_name()
            )));
        };
        self.line = node.line();
        php::binary(&self.access(), op, &a, &b)
            .map_err(|e| self.locate(e.into(), scope, node.line()))
    }

    fn has_some_every(
        &mut self,
        some: bool,
        subject: &Value,
        f: &Value,
        line: usize,
        scope: &Scope,
    ) -> Result<Value, Error> {
        let name = if some { "some" } else { "every" };
        let iterable = match subject {
            Value::Array(_) => true,
            Value::Object(o) => self.access().iterate(&**o).is_some(),
            _ => false,
        };
        if !iterable {
            return Err(self.runtime_error(
                scope,
                format!(
                    "The \"has {name}\" test expects a sequence or a mapping, got \"{}\".",
                    subject.type_name()
                ),
                line,
            ));
        }
        for (k, v) in self.iterable_pairs(subject) {
            let r = self.call_closure(f, vec![v, k], line)?;
            let t = php::truthy(&r);
            if some && t {
                return Ok(Value::Bool(true));
            }
            if !some && !t {
                return Ok(Value::Bool(false));
            }
        }
        Ok(Value::Bool(!some))
    }
}
