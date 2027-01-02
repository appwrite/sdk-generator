//! A PHP string that is not valid UTF-8.
//!
//! [`Value::Str`](super::Value::Str) is always UTF-8; invalid bytes wrap via [`Value::from_bytes`](super::Value::from_bytes).
//! Byte-transparent uses see the lossy U+FFFD form; char-splitting functions and `/u` regexes raise "Malformed UTF-8".

use super::{Object, Value};
use crate::error::Error;
use std::any::Any;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
/// A byte string that is not valid UTF-8, kept as-is so charset-aware filters see the original bytes.
pub struct InvalidUtf8 {
    bytes: Vec<u8>,
}

impl InvalidUtf8 {
    /// Wraps `bytes`.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { bytes }
    }

    /// The original bytes.
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The text with invalid sequences replaced by U+FFFD.
    pub fn lossy(&self) -> String {
        String::from_utf8_lossy(&self.bytes).into_owned()
    }
}

impl Object for InvalidUtf8 {
    fn type_name(&self) -> &str {
        "string"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn to_php_string(&self) -> Option<Result<String, Error>> {
        Some(Ok(self.lossy()))
    }

    fn compare_to(&self, other: &dyn Object) -> Option<i32> {
        let o = other.as_any().downcast_ref::<InvalidUtf8>()?;
        Some(match self.bytes.cmp(&o.bytes) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        })
    }
}

impl Value {
    /// A PHP string from raw bytes: a `Str` when valid UTF-8, an [`InvalidUtf8`] object otherwise.
    pub fn from_bytes(bytes: &[u8]) -> Value {
        match std::str::from_utf8(bytes) {
            Ok(s) => Value::str(s),
            Err(_) => Value::Object(Arc::new(InvalidUtf8::new(bytes.to_vec()))),
        }
    }

    /// Whether the value is a string that is not valid UTF-8.
    pub fn is_invalid_utf8(&self) -> bool {
        matches!(self, Value::Object(o) if o.as_any().is::<InvalidUtf8>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Other;

    impl Object for Other {
        fn type_name(&self) -> &str {
            "Other"
        }

        fn as_any(&self) -> &dyn Any {
            self
        }
    }

    #[test]
    fn valid_bytes_become_strings() {
        assert_eq!(Value::from_bytes(b"abc"), Value::str("abc"));
        assert!(!Value::from_bytes("é".as_bytes()).is_invalid_utf8());
    }

    #[test]
    fn invalid_bytes_keep_their_content() {
        let v = Value::from_bytes(b"\xC3(abc");
        assert!(v.is_invalid_utf8());
        let Value::Object(o) = &v else {
            panic!("object")
        };
        let s = o.as_any().downcast_ref::<InvalidUtf8>().expect("bytes");
        assert_eq!(s.bytes(), b"\xC3(abc");
        assert_eq!(s.lossy(), "\u{FFFD}(abc");
        assert_eq!(
            o.to_php_string().and_then(Result::ok).as_deref(),
            Some("\u{FFFD}(abc")
        );
        assert_eq!(v.type_name(), "string");
        assert_eq!(
            o.compare_to(&InvalidUtf8::new(b"\xC3(abc".to_vec())),
            Some(0)
        );
        assert_eq!(o.compare_to(&InvalidUtf8::new(b"\xC3)".to_vec())), Some(-1));
        assert_eq!(o.compare_to(&InvalidUtf8::new(b"\x01".to_vec())), Some(1));
        assert!(o.compare_to(&Other).is_none());
    }
}
