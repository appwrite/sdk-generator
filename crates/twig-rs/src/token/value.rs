//! Token values and PHP-compatible value semantics.

use std::borrow::Cow;
use std::fmt;

/// The value of a token: a string for most types, a number for `NUMBER_TYPE`.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenValue {
    /// A string value.
    Str(String),
    /// An integer value.
    Int(i64),
    /// A float value.
    Float(f64),
}

impl TokenValue {
    /// The string, if this is a string value.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            TokenValue::Str(s) => Some(s),
            _ => None,
        }
    }

    /// PHP truthiness: `''`, `'0'`, `0` and `0.0` are falsy.
    pub fn is_truthy(&self) -> bool {
        match self {
            TokenValue::Str(s) => !s.is_empty() && s != "0",
            TokenValue::Int(i) => *i != 0,
            TokenValue::Float(f) => *f != 0.0,
        }
    }

    /// The value as PHP's string cast would render it.
    pub fn to_php_string(&self) -> Cow<'_, str> {
        match self {
            TokenValue::Str(s) => Cow::Borrowed(s),
            TokenValue::Int(i) => Cow::Owned(i.to_string()),
            TokenValue::Float(f) => Cow::Owned(php_float_to_string(*f)),
        }
    }

    /// PHP's loose `==` against a string.
    pub fn loose_eq(&self, other: &str) -> bool {
        match self {
            TokenValue::Str(s) => loose_str_eq(s, other),
            TokenValue::Int(i) => numeric(other).is_some_and(|n| n == *i as f64),
            TokenValue::Float(f) => numeric(other).is_some_and(|n| n == *f),
        }
    }
}

impl fmt::Display for TokenValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_php_string())
    }
}

impl From<&str> for TokenValue {
    fn from(s: &str) -> Self {
        TokenValue::Str(s.to_owned())
    }
}

impl From<String> for TokenValue {
    fn from(s: String) -> Self {
        TokenValue::Str(s)
    }
}

impl From<i64> for TokenValue {
    fn from(i: i64) -> Self {
        TokenValue::Int(i)
    }
}

impl From<f64> for TokenValue {
    fn from(f: f64) -> Self {
        TokenValue::Float(f)
    }
}

/// Parses a PHP numeric string (leading whitespace allowed, trailing whitespace allowed).
fn numeric(s: &str) -> Option<f64> {
    let t = s.trim_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let first = t.bytes().next()?;
    if !(first.is_ascii_digit() || matches!(first, b'.' | b'+' | b'-')) {
        return None; // rejects "inf", "nan", "infinity" which Rust would parse
    }
    t.parse::<f64>().ok()
}

fn loose_str_eq(a: &str, b: &str) -> bool {
    match (numeric(a), numeric(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// Renders a float like PHP's `(string) $float` with the default `precision=14`.
pub fn php_float_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NAN".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-INF" } else { "INF" }.into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{:.13e}", value.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp10: i32 = exp.parse().unwrap_or(0);
    let mut digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    while digits.len() > 1 && digits.ends_with('0') {
        digits.pop();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if !(-4..14).contains(&exp10) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let esign = if exp10 < 0 { '-' } else { '+' };
        return format!("{sign}{first}.{rest}E{esign}{}", exp10.abs());
    }
    if exp10 >= 0 {
        let int_len = exp10 as usize + 1;
        if digits.len() <= int_len {
            digits.push_str(&"0".repeat(int_len - digits.len()));
            format!("{sign}{digits}")
        } else {
            let (int, frac) = digits.split_at(int_len);
            format!("{sign}{int}.{frac}")
        }
    } else {
        format!("{sign}0.{}{digits}", "0".repeat((-exp10 - 1) as usize))
    }
}
