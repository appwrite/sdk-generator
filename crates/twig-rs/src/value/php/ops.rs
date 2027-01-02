//! The binary operators of the core extension that map straight onto PHP operators.

use super::{
    PhpError, add, bit_and, bit_or, bit_xor, compare, div, floor_div, loose_eq, mul, pow, rem,
    strict_eq, sub, to_php_string,
};
use crate::value::{Access, Value};

/// A PHP-semantics binary operator (`and`/`or`/`??`/`..` are control flow or functions).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Spaceship,
    Same,
    NotSame,
    BitAnd,
    BitOr,
    BitXor,
    In,
    NotIn,
    StartsWith,
    EndsWith,
}

impl BinOp {
    /// The operator token used in golden files.
    pub fn symbol(self) -> &'static str {
        match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::FloorDiv => "//",
            BinOp::Mod => "%",
            BinOp::Pow => "**",
            BinOp::Concat => "~",
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Gt => ">",
            BinOp::Le => "<=",
            BinOp::Ge => ">=",
            BinOp::Spaceship => "<=>",
            BinOp::Same => "===",
            BinOp::NotSame => "!==",
            BinOp::BitAnd => "b-and",
            BinOp::BitOr => "b-or",
            BinOp::BitXor => "b-xor",
            BinOp::In => "in",
            BinOp::NotIn => "not in",
            BinOp::StartsWith => "starts with",
            BinOp::EndsWith => "ends with",
        }
    }

    pub fn from_symbol(s: &str) -> Option<BinOp> {
        const ALL: [BinOp; 24] = [
            BinOp::Add,
            BinOp::Sub,
            BinOp::Mul,
            BinOp::Div,
            BinOp::FloorDiv,
            BinOp::Mod,
            BinOp::Pow,
            BinOp::Concat,
            BinOp::Eq,
            BinOp::Ne,
            BinOp::Lt,
            BinOp::Gt,
            BinOp::Le,
            BinOp::Ge,
            BinOp::Spaceship,
            BinOp::Same,
            BinOp::NotSame,
            BinOp::BitAnd,
            BinOp::BitOr,
            BinOp::BitXor,
            BinOp::In,
            BinOp::NotIn,
            BinOp::StartsWith,
            BinOp::EndsWith,
        ];
        ALL.into_iter().find(|o| o.symbol() == s)
    }
}

/// `CoreExtension::inFilter()`.
pub fn in_filter(acc: &Access<'_>, value: &Value, container: &Value) -> Result<bool, PhpError> {
    let haystack = match container {
        Value::Str(s) => Some(s.as_ref()),
        Value::Markup(m) => Some(m.content()),
        _ => None,
    };
    if let Some(haystack) = haystack {
        return Ok(match value {
            Value::Str(needle) => needle.is_empty() || haystack.contains(needle.as_ref()),
            Value::Markup(needle) => {
                needle.content().is_empty() || haystack.contains(needle.content())
            }
            Value::Int(_) | Value::Float(_) => {
                let needle = to_php_string(acc, value)?;
                needle.is_empty() || haystack.contains(&needle)
            }
            _ => false,
        });
    }

    // Upstream stringifies a Markup needle before comparing it with the elements.
    let needle;
    let value = match value {
        Value::Markup(m) => {
            needle = Value::str(m.content());
            &needle
        }
        other => other,
    };
    let contains = |item: &Value| -> Result<bool, PhpError> {
        let hit = if matches!(value, Value::Object(_)) {
            strict_eq(value, item)
        } else {
            compare_in(acc, value, item)?
        };
        Ok(hit)
    };
    match container {
        Value::Array(a) => {
            for item in a.values() {
                if contains(item)? {
                    return Ok(true);
                }
            }
        }
        Value::Object(o) => {
            let Some(pairs) = acc.iterate(&**o) else {
                return Ok(false);
            };
            for (_, item) in pairs {
                if contains(&item)? {
                    return Ok(true);
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(false)
}

fn compare_in(acc: &Access<'_>, a: &Value, b: &Value) -> Result<bool, PhpError> {
    Ok(compare(acc, a, b)? == 0)
}

/// Applies `op` with PHP semantics.
pub fn binary(acc: &Access<'_>, op: BinOp, l: &Value, r: &Value) -> Result<Value, PhpError> {
    Ok(match op {
        BinOp::Add => add(l, r)?,
        BinOp::Sub => sub(l, r)?,
        BinOp::Mul => mul(l, r)?,
        BinOp::Div => div(l, r)?,
        BinOp::FloorDiv => floor_div(l, r)?,
        BinOp::Mod => rem(l, r)?,
        BinOp::Pow => pow(l, r)?,
        BinOp::Concat => {
            let mut s = to_php_string(acc, l)?;
            s.push_str(&to_php_string(acc, r)?);
            Value::from(s)
        }
        BinOp::Eq => Value::Bool(loose_eq(acc, l, r)?),
        BinOp::Ne => Value::Bool(!loose_eq(acc, l, r)?),
        // `a > b` is evaluated by PHP as `b < a`.
        BinOp::Lt => Value::Bool(compare(acc, l, r)? < 0),
        BinOp::Gt => Value::Bool(compare(acc, r, l)? < 0),
        BinOp::Le => Value::Bool(compare(acc, l, r)? <= 0),
        BinOp::Ge => Value::Bool(compare(acc, r, l)? <= 0),
        BinOp::Spaceship => Value::Int(i64::from(compare(acc, l, r)?)),
        BinOp::Same => Value::Bool(strict_eq(l, r)),
        BinOp::NotSame => Value::Bool(!strict_eq(l, r)),
        BinOp::BitAnd => bit_and(l, r)?,
        BinOp::BitOr => bit_or(l, r)?,
        BinOp::BitXor => bit_xor(l, r)?,
        BinOp::In => Value::Bool(in_filter(acc, l, r)?),
        BinOp::NotIn => Value::Bool(!in_filter(acc, l, r)?),
        BinOp::StartsWith | BinOp::EndsWith => {
            let (Some(a), Some(b)) = (l.as_str(), r.as_str()) else {
                return Ok(Value::Bool(false));
            };
            Value::Bool(if op == BinOp::StartsWith {
                a.starts_with(b)
            } else {
                a.ends_with(b)
            })
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(op: &str, a: Value, b: Value) -> Value {
        let op = BinOp::from_symbol(op).expect("op");
        binary(&Access::open(), op, &a, &b).unwrap_or(Value::Null)
    }

    #[test]
    fn symbols_roundtrip() {
        for s in ["+", "//", "not in", "starts with", "b-xor", "<=>", "~"] {
            assert_eq!(BinOp::from_symbol(s).map(BinOp::symbol), Some(s));
        }
        assert!(BinOp::from_symbol("nope").is_none());
    }

    #[test]
    fn operators() {
        assert_eq!(run("~", Value::Bool(true), Value::str("")), Value::str("1"));
        assert_eq!(run(">", Value::Int(2), Value::Int(1)), Value::Bool(true));
        assert_eq!(
            run(">=", Value::Float(f64::NAN), Value::Int(1)),
            Value::Bool(false)
        );
        assert_eq!(run("<=", Value::Int(1), Value::Int(1)), Value::Bool(true));
        assert_eq!(run("!=", Value::Int(1), Value::Int(2)), Value::Bool(true));
        assert_eq!(
            run("===", Value::Int(1), Value::Float(1.0)),
            Value::Bool(false)
        );
        assert_eq!(
            run("!==", Value::Int(1), Value::Float(1.0)),
            Value::Bool(true)
        );
        assert_eq!(
            run("starts with", Value::str("abc"), Value::str("ab")),
            Value::Bool(true)
        );
        assert_eq!(
            run("ends with", Value::str("abc"), Value::str("bc")),
            Value::Bool(true)
        );
        assert_eq!(
            run("starts with", Value::Int(1), Value::str("1")),
            Value::Bool(false)
        );
        assert_eq!(run("<=>", Value::Int(1), Value::Int(2)), Value::Int(-1));
    }

    #[test]
    fn containment() {
        let acc = Access::open();
        let arr = Value::list([Value::Int(1), Value::str("a")]);
        assert!(in_filter(&acc, &Value::str("1"), &arr).unwrap_or(false));
        assert!(!in_filter(&acc, &Value::Int(2), &arr).unwrap_or(true));
        assert!(in_filter(&acc, &Value::str(""), &Value::str("abc")).unwrap_or(false));
        assert!(in_filter(&acc, &Value::Int(2), &Value::str("a2")).unwrap_or(false));
        assert!(!in_filter(&acc, &Value::Null, &Value::str("a")).unwrap_or(true));
        assert!(!in_filter(&acc, &Value::Int(1), &Value::Int(1)).unwrap_or(true));
        assert_eq!(run("in", Value::Int(1), arr.clone()), Value::Bool(true));
        assert_eq!(run("not in", Value::Int(1), arr), Value::Bool(false));
        // A Markup needle is a string: "0" loosely equals false, an object would not.
        let zero = Value::Markup(std::sync::Arc::new(crate::value::Markup::new("0")));
        let falses = Value::list([Value::Bool(false)]);
        assert!(in_filter(&acc, &zero, &falses).unwrap_or(false));
    }
}
