//! PHP 8 loose comparison (`==`, `<=>`) and strict identity (`===`).

use super::{Num, PhpError, float_to_string, parse_numeric_prefix, to_php_string, truthy};
use crate::value::{Access, Array, Value};
use std::cmp::Ordering;
use std::sync::Arc;

fn norm(o: Ordering) -> i32 {
    match o {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

fn cmp_f64(a: f64, b: f64) -> i32 {
    if a == b {
        0
    } else if a < b {
        -1
    } else {
        1
    }
}

fn cmp_str(a: &str, b: &str) -> i32 {
    norm(a.as_bytes().cmp(b.as_bytes()))
}

fn numeric_whole(s: &str) -> Option<Num> {
    match parse_numeric_prefix(s) {
        Some((n, true)) => Some(n),
        _ => None,
    }
}

fn cmp_nums(a: Num, b: Num) -> i32 {
    match (a, b) {
        (Num::Int(x), Num::Int(y)) => norm(x.cmp(&y)),
        (x, y) => cmp_f64(x.to_f64(), y.to_f64()),
    }
}

/// Number against string (`$num <=> "str"`).
fn cmp_num_str(n: Num, s: &str) -> i32 {
    match numeric_whole(s) {
        Some(sn) => cmp_nums(n, sn),
        None => {
            let ns = match n {
                Num::Int(i) => i.to_string(),
                Num::Float(f) => float_to_string(f),
            };
            cmp_str(&ns, s)
        }
    }
}

fn cmp_str_str(a: &str, b: &str) -> i32 {
    if a == b {
        return 0;
    }
    match (numeric_whole(a), numeric_whole(b)) {
        (Some(x), Some(y)) => cmp_nums(x, y),
        _ => cmp_str(a, b),
    }
}

fn as_num(v: &Value) -> Option<Num> {
    match v {
        Value::Int(i) => Some(Num::Int(*i)),
        Value::Float(f) => Some(Num::Float(*f)),
        _ => None,
    }
}

fn cmp_arrays(acc: &Access<'_>, a: &Array, b: &Array) -> Result<i32, PhpError> {
    if a.len() != b.len() {
        return Ok(if a.len() < b.len() { -1 } else { 1 });
    }
    for (k, va) in a.iter() {
        let Some(vb) = b.get(k) else { return Ok(1) };
        let c = compare(acc, va, vb)?;
        if c != 0 {
            return Ok(c);
        }
    }
    Ok(0)
}

/// `$a <=> $b` with PHP 8 semantics; uncomparable pairs (NaN, arrays with different keys) give 1.
pub fn compare(acc: &Access<'_>, a: &Value, b: &Value) -> Result<i32, PhpError> {
    use Value::*;
    // Markup is an object with __toString: it compares as its string content.
    if let (Markup(m), Str(_) | Int(_) | Float(_)) = (a, b) {
        return compare(acc, &Value::str(m.content()), b);
    }
    if let (Str(_) | Int(_) | Float(_), Markup(m)) = (a, b) {
        return compare(acc, a, &Value::str(m.content()));
    }
    Ok(match (a, b) {
        (Int(_) | Float(_), Int(_) | Float(_)) => match (as_num(a), as_num(b)) {
            (Some(x), Some(y)) => cmp_nums(x, y),
            _ => 1,
        },
        (Str(x), Str(y)) => cmp_str_str(x, y),
        (Null, Null) => 0,
        (Null, Str(s)) => -i32::from(!s.is_empty()),
        (Str(s), Null) => i32::from(!s.is_empty()),
        (Null | Bool(_), _) | (_, Null | Bool(_)) => norm(truthy(a).cmp(&truthy(b))),
        (Float(f), Str(_)) | (Str(_), Float(f)) if f.is_nan() => 1,
        (Int(_) | Float(_), Str(s)) => as_num(a).map_or(1, |n| cmp_num_str(n, s)),
        (Str(s), Int(_) | Float(_)) => as_num(b).map_or(1, |n| -cmp_num_str(n, s)),
        (Array(x), Array(y)) => cmp_arrays(acc, x, y)?,
        (Array(_), _) => 1,
        (_, Array(_)) => -1,
        (Object(x), Object(y)) => {
            if Arc::ptr_eq(x, y) {
                0
            } else {
                x.compare_to(&**y).unwrap_or(1)
            }
        }
        (Markup(x), Markup(y)) => {
            if x == y {
                0
            } else {
                cmp_str(x.content(), y.content()).max(1)
            }
        }
        (Object(_), Str(s)) => cmp_str(&to_php_string(acc, a)?, s),
        (Str(s), Object(_)) => cmp_str(s, &to_php_string(acc, b)?),
        (Markup(_), Object(_)) | (Object(_), Markup(_)) => 1,
        (Object(_), _) => 1,
        (_, Object(_)) => -1,
        (Markup(_), _) => 1,
        (_, Markup(_)) => -1,
    })
}

/// `$a == $b`.
pub fn loose_eq(acc: &Access<'_>, a: &Value, b: &Value) -> Result<bool, PhpError> {
    Ok(compare(acc, a, b)? == 0)
}

/// `$a === $b`.
pub fn strict_eq(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Null, Null) => true,
        (Bool(x), Bool(y)) => x == y,
        (Int(x), Int(y)) => x == y,
        (Float(x), Float(y)) => x == y,
        (Str(x), Str(y)) => x == y,
        (Array(x), Array(y)) => Arc::ptr_eq(x, y) || **x == **y,
        (Markup(x), Markup(y)) => Arc::ptr_eq(x, y) || **x == **y,
        (Object(x), Object(y)) => std::ptr::addr_eq(Arc::as_ptr(x), Arc::as_ptr(y)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(a: Value, b: Value) -> i32 {
        compare(&Access::open(), &a, &b).unwrap_or(99)
    }

    #[test]
    fn php8_rules() {
        assert_eq!(c(Value::Int(0), Value::str("a")), -1);
        assert_eq!(c(Value::Int(1), Value::str("1 ")), 0);
        assert_eq!(c(Value::str(" 1"), Value::Int(1)), 0);
        assert_eq!(c(Value::str("10"), Value::str("1e1")), 0);
        assert_eq!(c(Value::Null, Value::str("")), 0);
        assert_eq!(c(Value::Null, Value::str("a")), -1);
        assert_eq!(c(Value::str("a"), Value::Null), 1);
        assert_eq!(c(Value::Null, Value::Int(-1)), -1);
        assert_eq!(c(Value::Bool(true), Value::str("a")), 0);
        assert_eq!(c(Value::Float(f64::NAN), Value::Int(1)), 1);
        assert_eq!(c(Value::Float(1.5), Value::str("1.5")), 0);
        assert_eq!(c(Value::Float(1.5), Value::str("x")), -1);
        assert_eq!(c(Value::str("abc"), Value::str("abd")), -1);
        assert_eq!(c(Value::Int(2), Value::Int(1)), 1);
    }

    #[test]
    fn arrays_and_objects() {
        let a = Value::list([Value::Int(1), Value::Int(2)]);
        let b = Value::list([Value::Int(1), Value::Int(3)]);
        assert_eq!(c(a.clone(), b.clone()), -1);
        assert_eq!(c(a.clone(), Value::list([Value::Int(1)])), 1);
        assert_eq!(c(a.clone(), Value::Int(1)), 1);
        assert_eq!(c(Value::Int(1), a.clone()), -1);
        let mut m = Array::new();
        m.insert_str("a", Value::Int(1));
        assert_eq!(c(Value::array(m.clone()), Value::list([Value::Int(1)])), 1);
        assert_eq!(c(Value::array(m.clone()), Value::array(m)), 0);
        assert_eq!(c(Value::list([]), Value::Bool(false)), 0);
    }

    #[test]
    fn markup_compares_as_string() {
        let m = Value::Markup(Arc::new(crate::value::Markup::new("a")));
        assert_eq!(c(m.clone(), Value::str("a")), 0);
        assert_eq!(c(Value::str("b"), m.clone()), 1);
        assert_eq!(c(m.clone(), m.clone()), 0);
        let n = Value::Markup(Arc::new(crate::value::Markup::new("b")));
        assert_eq!(c(m.clone(), n), 1);
        assert_eq!(c(m.clone(), Value::list([])), -1);
        assert_eq!(c(Value::list([]), m.clone()), 1);
        assert!(!strict_eq(&m, &Value::str("a")));
        assert!(strict_eq(&m, &m.clone()));
    }

    #[test]
    fn strictness() {
        assert!(strict_eq(&Value::Float(0.0), &Value::Float(-0.0)));
        assert!(!strict_eq(&Value::Int(1), &Value::Float(1.0)));
        assert!(!strict_eq(&Value::Float(f64::NAN), &Value::Float(f64::NAN)));
        assert!(strict_eq(
            &Value::list([Value::Int(1)]),
            &Value::list([Value::Int(1)])
        ));
        assert!(!strict_eq(&Value::Null, &Value::Bool(false)));
        assert!(loose_eq(&Access::open(), &Value::Null, &Value::Bool(false)).unwrap_or(false));
    }
}
