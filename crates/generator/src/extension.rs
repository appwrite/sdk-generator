use serde_json::{Map, Value};
use utopia_openapi::model::Extensions;

/// The vendor extension the generator reads.
pub const APPWRITE: &str = "x-appwrite";

/// What the extension says.
pub trait Extended {
    /// A key of `x-appwrite`, when it is there and not null.
    fn appwrite(&self, key: &str) -> Option<&Value>;
}

impl Extended for Extensions {
    fn appwrite(&self, key: &str) -> Option<&Value> {
        self.get(APPWRITE)?.get(key).filter(|value| !value.is_null())
    }
}

/// The values of a PHP array: a list, or an object.
pub fn items(value: &Value) -> Option<Vec<&Value>> {
    match value {
        Value::Array(items) => Some(items.iter().collect()),
        Value::Object(object) => Some(object.values().collect()),
        _ => None,
    }
}

/// A key that is there and not null.
pub fn present<'a>(object: &'a Map<String, Value>, key: &str) -> Option<&'a Value> {
    object.get(key).filter(|value| !value.is_null())
}

/// `(string) $value`.
pub fn text(value: &Value) -> String {
    php_std::value::to_string(value).unwrap_or_else(|| "Array".to_owned())
}
