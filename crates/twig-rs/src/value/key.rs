//! Array keys with PHP normalisation.

use super::Value;
use std::fmt;
use std::sync::Arc;

/// An array key: PHP arrays only know integer and string keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// An integer key.
    Int(i64),
    /// A string key (never a decimal integer string).
    Str(Arc<str>),
}

/// A borrowed, already normalised key: looks an entry up without allocating an `Arc<str>`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum KeyRef<'a> {
    Int(i64),
    Str(&'a str),
}

impl<'a> KeyRef<'a> {
    /// Normalises like [`Key::from_str_normalized`] but borrows.
    pub(crate) fn normalized(s: &'a str) -> KeyRef<'a> {
        match canonical_int(s) {
            Some(i) => KeyRef::Int(i),
            None => KeyRef::Str(s),
        }
    }
}

// `Key` and `KeyRef` must hash identically (hash-map lookup through `ordmap::Equivalent`).
impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Key::Int(i) => KeyRef::Int(*i).hash(state),
            Key::Str(s) => KeyRef::Str(s).hash(state),
        }
    }
}

impl std::hash::Hash for KeyRef<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            KeyRef::Int(i) => {
                state.write_u8(0);
                state.write_i64(*i);
            }
            KeyRef::Str(s) => {
                state.write_u8(1);
                s.hash(state);
            }
        }
    }
}

impl super::ordmap::Equivalent for KeyRef<'_> {
    fn equivalent(&self, key: &Key) -> bool {
        match (self, key) {
            (KeyRef::Int(a), Key::Int(b)) => a == b,
            (KeyRef::Str(a), Key::Str(b)) => *a == &**b,
            _ => false,
        }
    }
}

impl Key {
    /// Normalises a string the way PHP does: canonical decimal integers become
    /// integer keys (`"5"` -> `5`, but `"05"`, `"-0"` and `"5.0"` stay strings).
    pub fn from_str_normalized(s: &str) -> Key {
        match canonical_int(s) {
            Some(i) => Key::Int(i),
            None => Key::Str(Arc::from(s)),
        }
    }

    /// The key a value maps to when used as an array index, `None` for arrays and objects.
    pub fn from_value(v: &Value) -> Option<Key> {
        Some(match v {
            Value::Null => Key::Str(Arc::from("")),
            Value::Bool(b) => Key::Int(i64::from(*b)),
            Value::Int(i) => Key::Int(*i),
            Value::Float(f) => Key::Int(super::php::float_to_int(*f)),
            Value::Str(s) => Key::from_str_normalized(s),
            Value::Markup(m) => Key::from_str_normalized(m.content()),
            Value::Array(_) | Value::Object(_) => return None,
        })
    }

    /// The key as a value (integer keys stay integers).
    pub fn to_value(&self) -> Value {
        match self {
            Key::Int(i) => Value::Int(*i),
            Key::Str(s) => Value::Str(s.clone()),
        }
    }
}

fn canonical_int(s: &str) -> Option<i64> {
    let digits = s.strip_prefix('-').unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if digits.len() > 1 && digits.starts_with('0') {
        return None;
    }
    if s == "-0" {
        return None;
    }
    s.parse().ok()
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Key::Int(i) => write!(f, "{i}"),
            Key::Str(s) => f.write_str(s),
        }
    }
}

impl From<i64> for Key {
    fn from(i: i64) -> Self {
        Key::Int(i)
    }
}

impl From<&str> for Key {
    /// Normalising conversion (`"5"` becomes `Key::Int(5)`).
    fn from(s: &str) -> Self {
        Key::from_str_normalized(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_like_php() {
        assert_eq!(Key::from("5"), Key::Int(5));
        assert_eq!(Key::from("-5"), Key::Int(-5));
        assert_eq!(Key::from("0"), Key::Int(0));
        for s in ["05", "-0", "5.0", " 5", "", "-", "9223372036854775808", "a"] {
            assert!(matches!(Key::from(s), Key::Str(_)), "{s}");
        }
        assert_eq!(Key::from("9223372036854775807"), Key::Int(i64::MAX));
    }

    #[test]
    fn values_map_to_keys() {
        assert_eq!(Key::from_value(&Value::Null), Some(Key::from("")));
        assert_eq!(Key::from_value(&Value::Bool(true)), Some(Key::Int(1)));
        assert_eq!(Key::from_value(&Value::Float(2.9)), Some(Key::Int(2)));
        assert_eq!(Key::from_value(&Value::from("7")), Some(Key::Int(7)));
        assert_eq!(Key::from_value(&Value::Array(Default::default())), None);
        assert_eq!(Key::Int(3).to_value(), Value::Int(3));
        assert_eq!(Key::from("a").to_string(), "a");
        assert_eq!(Key::from(4).to_string(), "4");
    }
}
