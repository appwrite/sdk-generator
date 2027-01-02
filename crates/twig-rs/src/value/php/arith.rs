//! Arithmetic and bitwise operators with PHP's overflow and conversion rules.

use super::{Num, PhpError, float_to_int, parse_numeric_prefix};
use crate::value::Value;

fn type_of(v: &Value) -> String {
    v.type_name()
}

/// Converts an operand like PHP's arithmetic does; non-numeric strings, arrays and
/// objects are a `TypeError` naming both operand types.
fn operand(v: &Value, l: &Value, op: &str, r: &Value) -> Result<Num, PhpError> {
    match v {
        Value::Null => Ok(Num::Int(0)),
        Value::Bool(b) => Ok(Num::Int(i64::from(*b))),
        Value::Int(i) => Ok(Num::Int(*i)),
        Value::Float(f) => Ok(Num::Float(*f)),
        Value::Str(s) => parse_numeric_prefix(s)
            .map(|(n, _)| n)
            .ok_or_else(|| PhpError::unsupported_operands(&type_of(l), op, &type_of(r))),
        Value::Markup(_) | Value::Array(_) | Value::Object(_) => {
            Err(PhpError::unsupported_operands(&type_of(l), op, &type_of(r)))
        }
    }
}

fn operands(l: &Value, op: &str, r: &Value) -> Result<(Num, Num), PhpError> {
    Ok((operand(l, l, op, r)?, operand(r, l, op, r)?))
}

/// `$a + $b` (also the array union).
pub fn add(l: &Value, r: &Value) -> Result<Value, PhpError> {
    if let (Value::Array(a), Value::Array(b)) = (l, r) {
        let mut out = (**a).clone();
        for (k, v) in b.iter() {
            if !out.contains_key(k) {
                out.insert(k.clone(), v.clone());
            }
        }
        return Ok(Value::array(out));
    }
    Ok(match operands(l, "+", r)? {
        (Num::Int(a), Num::Int(b)) => a
            .checked_add(b)
            .map_or(Value::Float(a as f64 + b as f64), Value::Int),
        (a, b) => Value::Float(a.to_f64() + b.to_f64()),
    })
}

pub fn sub(l: &Value, r: &Value) -> Result<Value, PhpError> {
    Ok(match operands(l, "-", r)? {
        (Num::Int(a), Num::Int(b)) => a
            .checked_sub(b)
            .map_or(Value::Float(a as f64 - b as f64), Value::Int),
        (a, b) => Value::Float(a.to_f64() - b.to_f64()),
    })
}

pub fn mul(l: &Value, r: &Value) -> Result<Value, PhpError> {
    Ok(match operands(l, "*", r)? {
        (Num::Int(a), Num::Int(b)) => a
            .checked_mul(b)
            .map_or(Value::Float(a as f64 * b as f64), Value::Int),
        (a, b) => Value::Float(a.to_f64() * b.to_f64()),
    })
}

/// `$a / $b`: an integer when both operands are integers and the division is exact.
pub fn div(l: &Value, r: &Value) -> Result<Value, PhpError> {
    let (a, b) = operands(l, "/", r)?;
    if b.to_f64() == 0.0 {
        return Err(PhpError::exception(
            "DivisionByZeroError",
            "Division by zero",
        ));
    }
    Ok(match (a, b) {
        (Num::Int(x), Num::Int(y)) => match (x.checked_rem(y), x.checked_div(y)) {
            (Some(0), Some(q)) => Value::Int(q),
            _ => Value::Float(x as f64 / y as f64),
        },
        (x, y) => Value::Float(x.to_f64() / y.to_f64()),
    })
}

/// `$a // $b` is `(int) floor($a / $b)`.
pub fn floor_div(l: &Value, r: &Value) -> Result<Value, PhpError> {
    Ok(match div(l, r)? {
        Value::Int(i) => Value::Int(float_to_int((i as f64).floor())),
        Value::Float(f) => Value::Int(float_to_int(f.floor())),
        other => other,
    })
}

fn to_int_operand(n: Num) -> i64 {
    match n {
        Num::Int(i) => i,
        Num::Float(f) => float_to_int(f),
    }
}

/// `$a % $b` on integers (floats are truncated).
pub fn rem(l: &Value, r: &Value) -> Result<Value, PhpError> {
    let (a, b) = operands(l, "%", r)?;
    let (a, b) = (to_int_operand(a), to_int_operand(b));
    if b == 0 {
        return Err(PhpError::exception("DivisionByZeroError", "Modulo by zero"));
    }
    Ok(Value::Int(a.checked_rem(b).unwrap_or(0)))
}

/// `$a ** $b`.
pub fn pow(l: &Value, r: &Value) -> Result<Value, PhpError> {
    Ok(match operands(l, "**", r)? {
        (Num::Int(base), Num::Int(exp)) if exp >= 0 => int_pow(base, exp),
        (a, b) => Value::Float(a.to_f64().powf(b.to_f64())),
    })
}

/// PHP's square-and-multiply with overflow to float (`pow_function_base`).
fn int_pow(base: i64, exp: i64) -> Value {
    let (mut acc, mut sq, mut i) = (1_i64, base, exp);
    while i >= 1 {
        if i % 2 == 1 {
            i -= 1;
            match acc.checked_mul(sq) {
                Some(v) => acc = v,
                None => {
                    return Value::Float((acc as f64 * sq as f64) * (sq as f64).powf(i as f64));
                }
            }
        } else {
            i /= 2;
            match sq.checked_mul(sq) {
                Some(v) => sq = v,
                None => {
                    return Value::Float(acc as f64 * (sq as f64 * sq as f64).powf(i as f64));
                }
            }
        }
    }
    Value::Int(acc)
}

/// `-$a`, compiled by PHP as `$a * -1`.
pub fn neg(v: &Value) -> Result<Value, PhpError> {
    mul(v, &Value::Int(-1))
}

/// `+$a`, compiled by PHP as `$a * 1`.
pub fn pos(v: &Value) -> Result<Value, PhpError> {
    mul(v, &Value::Int(1))
}

fn bitwise(
    l: &Value,
    op: &str,
    r: &Value,
    ints: fn(i64, i64) -> i64,
    bytes: fn(u8, u8) -> u8,
) -> Result<Value, PhpError> {
    if let (Value::Str(a), Value::Str(b)) = (l, r) {
        let raw: Vec<u8> = if op == "|" || op == "^" && a.len() != b.len() {
            let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
            let mut out = long.as_bytes().to_vec();
            if op == "|" {
                for (o, s) in out.iter_mut().zip(short.bytes()) {
                    *o = bytes(*o, s);
                }
                out
            } else {
                out.iter()
                    .zip(short.bytes())
                    .map(|(x, y)| bytes(*x, y))
                    .collect()
            }
        } else {
            a.bytes().zip(b.bytes()).map(|(x, y)| bytes(x, y)).collect()
        };
        return Ok(Value::str(String::from_utf8_lossy(&raw)));
    }
    let (a, b) = operands(l, op, r)?;
    Ok(Value::Int(ints(to_int_operand(a), to_int_operand(b))))
}

pub fn bit_and(l: &Value, r: &Value) -> Result<Value, PhpError> {
    bitwise(l, "&", r, |a, b| a & b, |a, b| a & b)
}

pub fn bit_or(l: &Value, r: &Value) -> Result<Value, PhpError> {
    bitwise(l, "|", r, |a, b| a | b, |a, b| a | b)
}

pub fn bit_xor(l: &Value, r: &Value) -> Result<Value, PhpError> {
    bitwise(l, "^", r, |a, b| a ^ b, |a, b| a ^ b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i(v: i64) -> Value {
        Value::Int(v)
    }

    #[test]
    fn overflow_goes_to_float() {
        assert_eq!(
            add(&i(i64::MAX), &i(1)).unwrap_or_default(),
            Value::Float(9.223_372_036_854_776e18)
        );
        assert_eq!(
            sub(&i(i64::MIN), &i(1)).unwrap_or_default(),
            Value::Float(-9.223_372_036_854_776e18)
        );
        assert_eq!(
            mul(&i(i64::MAX), &i(2)).unwrap_or_default(),
            Value::Float(1.844_674_407_370_955_2e19)
        );
        assert_eq!(
            neg(&i(i64::MIN)).unwrap_or_default(),
            Value::Float(9.223_372_036_854_776e18)
        );
        assert_eq!(
            add(&Value::str("5 apples"), &i(3)).unwrap_or_default(),
            i(8)
        );
        assert_eq!(
            add(&Value::Null, &Value::Bool(true)).unwrap_or_default(),
            i(1)
        );
    }

    #[test]
    fn division_family() {
        assert_eq!(div(&i(6), &i(3)).unwrap_or_default(), i(2));
        assert_eq!(div(&i(1), &i(2)).unwrap_or_default(), Value::Float(0.5));
        assert_eq!(
            div(&i(i64::MIN), &i(-1)).unwrap_or_default(),
            Value::Float(9.223_372_036_854_776e18)
        );
        assert_eq!(floor_div(&i(7), &i(2)).unwrap_or_default(), i(3));
        assert_eq!(floor_div(&i(-7), &i(2)).unwrap_or_default(), i(-4));
        assert_eq!(
            floor_div(&Value::Float(7.5), &i(2)).unwrap_or_default(),
            i(3)
        );
        assert_eq!(rem(&i(-7), &i(3)).unwrap_or_default(), i(-1));
        assert_eq!(rem(&i(7), &Value::Float(2.5)).unwrap_or_default(), i(1));
        assert_eq!(rem(&i(i64::MIN), &i(-1)).unwrap_or_default(), i(0));
        assert_eq!(
            div(&i(1), &i(0)).unwrap_err().describe(),
            "DivisionByZeroError: Division by zero"
        );
        assert_eq!(
            rem(&i(1), &i(0)).unwrap_err().describe(),
            "DivisionByZeroError: Modulo by zero"
        );
    }

    #[test]
    fn powers() {
        assert_eq!(pow(&i(2), &i(10)).unwrap_or_default(), i(1024));
        assert_eq!(pow(&i(2), &i(-1)).unwrap_or_default(), Value::Float(0.5));
        assert_eq!(
            pow(&i(2), &i(63)).unwrap_or_default(),
            Value::Float(9.223_372_036_854_776e18)
        );
        assert_eq!(pow(&i(-1), &i(1001)).unwrap_or_default(), i(-1));
        assert_eq!(pow(&i(1), &i(1001)).unwrap_or_default(), i(1));
        assert_eq!(pow(&i(0), &i(5)).unwrap_or_default(), i(0));
        assert!(
            matches!(pow(&i(3), &i(100)), Ok(Value::Float(f)) if (f / 3f64.powf(100.0) - 1.0).abs() < 1e-12)
        );
        assert_eq!(
            pow(&Value::Float(2.0), &i(2)).unwrap_or_default(),
            Value::Float(4.0)
        );
    }

    #[test]
    fn type_errors_and_unions() {
        assert_eq!(
            add(&Value::str("abc"), &i(1)).unwrap_err().describe(),
            "TypeError: Unsupported operand types: string + int"
        );
        assert_eq!(
            add(&Value::list([]), &i(1)).unwrap_err().describe(),
            "TypeError: Unsupported operand types: array + int"
        );
        assert_eq!(
            neg(&Value::str("x")).unwrap_err().describe(),
            "TypeError: Unsupported operand types: string * int"
        );
        let u = add(&Value::list([i(1)]), &Value::list([i(2), i(3)])).unwrap_or_default();
        assert_eq!(u.as_array().map(|a| a.len()), Some(2));
        assert_eq!(pos(&i(4)).unwrap_or_default(), i(4));
    }

    #[test]
    fn bitwise_ops() {
        assert_eq!(bit_and(&i(6), &i(3)).unwrap_or_default(), i(2));
        assert_eq!(bit_or(&i(6), &i(3)).unwrap_or_default(), i(7));
        assert_eq!(bit_xor(&i(6), &i(3)).unwrap_or_default(), i(5));
        assert_eq!(bit_and(&Value::Float(1.5), &i(3)).unwrap_or_default(), i(1));
        assert_eq!(
            bit_and(&Value::str("a"), &Value::str("b"))
                .unwrap_or_default()
                .as_str(),
            Some("`")
        );
        assert_eq!(
            bit_or(&Value::str("a"), &Value::str("bc"))
                .unwrap_or_default()
                .as_str(),
            Some("cc")
        );
        assert_eq!(
            bit_xor(&Value::str("a"), &Value::str("bc"))
                .unwrap_or_default()
                .as_str(),
            Some("\u{3}")
        );
        assert!(bit_and(&Value::list([]), &i(1)).is_err());
    }
}
