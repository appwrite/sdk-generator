//! Truthiness and scalar conversions.

use super::{Num, PhpError, float_to_int, float_to_string, parse_numeric_prefix};
use crate::value::{Access, Value};

/// PHP `(bool)`. A `Markup` is an object and therefore always true.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(i) => *i != 0,
        Value::Float(f) => *f != 0.0,
        Value::Str(s) => !(s.is_empty() || &**s == "0"),
        Value::Array(a) => !a.is_empty(),
        Value::Markup(_) | Value::Object(_) => true,
    }
}

/// PHP `(string)`. Arrays become `Array` (PHP also raises a warning).
pub fn to_php_string(acc: &Access<'_>, v: &Value) -> Result<String, PhpError> {
    Ok(match v {
        Value::Null => String::new(),
        Value::Bool(true) => "1".into(),
        Value::Bool(false) => String::new(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => float_to_string(*f),
        Value::Str(s) => s.to_string(),
        Value::Array(_) => "Array".into(),
        Value::Markup(m) => m.content().to_owned(),
        Value::Object(o) => acc.object_to_string(&**o)?,
    })
}

/// PHP `(int)`: lenient (non-numeric strings are 0, arrays are 0/1).
pub fn to_int(v: &Value) -> i64 {
    match v {
        Value::Null => 0,
        Value::Bool(b) => i64::from(*b),
        Value::Int(i) => *i,
        Value::Float(f) => float_to_int(*f),
        Value::Str(s) => str_to_num(s).map_or(0, |n| match n {
            Num::Int(i) => i,
            Num::Float(f) => float_to_int(f),
        }),
        Value::Markup(m) => str_to_num(m.content()).map_or(0, |n| match n {
            Num::Int(i) => i,
            Num::Float(f) => float_to_int(f),
        }),
        Value::Array(a) => i64::from(!a.is_empty()),
        Value::Object(_) => 1,
    }
}

/// PHP `(float)`.
pub fn to_float(v: &Value) -> f64 {
    match v {
        Value::Float(f) => *f,
        Value::Str(s) => str_to_num(s).map_or(0.0, Num::to_f64),
        Value::Markup(m) => str_to_num(m.content()).map_or(0.0, Num::to_f64),
        other => to_int(other) as f64,
    }
}

fn str_to_num(s: &str) -> Option<Num> {
    parse_numeric_prefix(s).map(|(n, _)| n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::Array;

    #[test]
    fn truthiness() {
        assert!(
            !truthy(&Value::str("0")) && truthy(&Value::str("0.0")) && truthy(&Value::str("00"))
        );
        assert!(!truthy(&Value::Float(-0.0)) && !truthy(&Value::Null) && !truthy(&Value::str("")));
        assert!(!truthy(&Value::array(Array::new())) && truthy(&Value::list([Value::Null])));
        assert!(truthy(&Value::Float(f64::NAN)));
    }

    #[test]
    fn conversions() {
        let acc = Access::open();
        let s = |v: Value| to_php_string(&acc, &v).unwrap_or_default();
        assert_eq!(s(Value::Bool(true)), "1");
        assert_eq!(s(Value::Bool(false)), "");
        assert_eq!(s(Value::Null), "");
        assert_eq!(s(Value::Float(1.0)), "1");
        assert_eq!(s(Value::list([])), "Array");
        assert_eq!(s(Value::Int(-4)), "-4");
        assert_eq!(to_int(&Value::str("12abc")), 12);
        assert_eq!(to_int(&Value::str("x")), 0);
        assert_eq!(to_int(&Value::Float(2.7)), 2);
        assert_eq!(to_int(&Value::Bool(true)), 1);
        assert_eq!(to_int(&Value::list([Value::Null])), 1);
        assert_eq!(to_float(&Value::str("1.5x")), 1.5);
        assert_eq!(to_float(&Value::Int(2)), 2.0);
        assert_eq!(to_float(&Value::Null), 0.0);
    }
}
