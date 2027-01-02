//! The runtime data model: [`Value`], the ordered [`Array`], [`Markup`] and the
//! [`Object`] extension point, plus the `php` module with PHP's scalar semantics.

mod access;
mod array;
mod bytes;
mod context_macro;
mod key;
mod markup;
mod object;
mod ordmap;
#[doc(hidden)]
pub mod php;
#[cfg(feature = "serde")]
mod serde;
mod to_value;

pub use access::{Access, Policy};
pub use array::Array;
pub use bytes::InvalidUtf8;
pub use key::Key;
pub use markup::Markup;
pub use object::Object;
pub use to_value::ToValue;
#[doc(hidden)]
pub use to_value::private as __private;

use std::sync::Arc;

/// A template value (the PHP `mixed`).
#[derive(Debug, Clone, Default)]
pub enum Value {
    #[default]
    /// PHP `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// A 64-bit integer.
    Int(i64),
    /// A 64-bit float.
    Float(f64),
    /// A string.
    Str(Arc<str>),
    /// An ordered PHP array (list or map).
    Array(Arc<Array>),
    /// Escaped text that is not escaped again (`Twig\Markup`).
    Markup(Arc<Markup>),
    /// A host object.
    Object(Arc<dyn Object>),
}

impl Value {
    /// A string value.
    pub fn str(s: impl AsRef<str>) -> Value {
        Value::Str(Arc::from(s.as_ref()))
    }

    /// An array value.
    pub fn array(a: Array) -> Value {
        Value::Array(Arc::new(a))
    }

    /// A list value with keys `0..n`.
    pub fn list(items: impl IntoIterator<Item = Value>) -> Value {
        Value::array(Array::from_list(items))
    }

    /// The PHP type name used in error messages (`gettype`-like, `get_debug_type`).
    pub fn type_name(&self) -> String {
        match self {
            Value::Null => "null".into(),
            Value::Bool(_) => "bool".into(),
            Value::Int(_) => "int".into(),
            Value::Float(_) => "float".into(),
            Value::Str(_) => "string".into(),
            Value::Array(_) => "array".into(),
            Value::Markup(_) => "Twig\\Markup".into(),
            Value::Object(o) => o.type_name().to_owned(),
        }
    }

    /// The string content of a plain or markup string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            Value::Markup(m) => Some(m.content()),
            _ => None,
        }
    }

    /// The array, if this is one.
    pub fn as_array(&self) -> Option<&Array> {
        match self {
            Value::Array(a) => Some(a),
            _ => None,
        }
    }

    /// Whether this is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// `is_string` (a `Markup` is an object in PHP, so it does not count).
    pub fn is_string(&self) -> bool {
        matches!(self, Value::Str(_))
    }
}

impl PartialEq for Value {
    /// PHP `===`.
    fn eq(&self, other: &Self) -> bool {
        php::strict_eq(self, other)
    }
}

impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}

impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}

impl From<i32> for Value {
    fn from(v: i32) -> Self {
        Value::Int(i64::from(v))
    }
}

impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Value::Int(i64::try_from(v).unwrap_or(i64::MAX))
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Float(v)
    }
}

impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::Str(Arc::from(v))
    }
}

impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::Str(Arc::from(v))
    }
}

impl From<Arc<str>> for Value {
    fn from(v: Arc<str>) -> Self {
        Value::Str(v)
    }
}

impl From<Array> for Value {
    fn from(v: Array) -> Self {
        Value::array(v)
    }
}

impl From<Vec<Value>> for Value {
    fn from(v: Vec<Value>) -> Self {
        Value::list(v)
    }
}

impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(v: Option<T>) -> Self {
        v.map_or(Value::Null, Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversions_and_names() {
        assert_eq!(Value::from(true).type_name(), "bool");
        assert_eq!(Value::from(1).type_name(), "int");
        assert_eq!(Value::from(1usize), Value::Int(1));
        assert_eq!(Value::from(1.5).type_name(), "float");
        assert_eq!(Value::from("a").type_name(), "string");
        assert_eq!(Value::from(String::from("a")).as_str(), Some("a"));
        assert_eq!(Value::from(Arc::<str>::from("a")).as_str(), Some("a"));
        assert_eq!(Value::Null.type_name(), "null");
        assert_eq!(Value::list([Value::Int(1)]).type_name(), "array");
        assert!(Value::from(Array::new()).as_array().is_some());
        assert!(Value::from(vec![Value::Null]).as_array().is_some());
        assert_eq!(Value::from(None::<i64>), Value::Null);
        assert_eq!(Value::from(Some(3i64)), Value::Int(3));
        assert!(Value::default().is_null());
        assert!(Value::str("x").is_string());
        let m = Value::Markup(Arc::new(Markup::new("x")));
        assert_eq!(m.type_name(), "Twig\\Markup");
        assert_eq!(m.as_str(), Some("x"));
        assert!(!m.is_string());
    }
}
