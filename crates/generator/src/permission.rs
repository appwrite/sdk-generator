use php_std::json::{self, Flags};
use serde_json::Value;

use crate::pattern;

/// A permission whose parts can go between quotes in every language.
const PERMISSION: &str = r#"/^(read|update|delete|write)\("([a-z]+(?::[^"'\\$`\p{Cc}\x{2028}\x{2029}]+)?)"\)$/Du"#;

/// Whether an example is a list of permissions, such as `["read(\"any\")"]`.
pub fn is_list(example: &str) -> bool {
    match json::decode_value(example.as_bytes(), 512, Flags::default()) {
        Ok(Value::Array(permissions)) => !permissions.is_empty() && permissions.iter().all(is_permission),
        Ok(Value::Object(permissions)) => !permissions.is_empty() && permissions.values().all(is_permission),
        _ => false,
    }
}

fn is_permission(permission: &Value) -> bool {
    permission.as_str().is_some_and(|permission| pattern::matches(PERMISSION, permission))
}
