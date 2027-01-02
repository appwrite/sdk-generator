use php_std::json::{self, Flags};
use serde_json::Value;

const ACTIONS: [&str; 4] = ["read", "update", "delete", "write"];

/// Whether an example is a list of permissions, such as `["read(\"any\")"]`.
pub fn is_list(example: &str) -> bool {
    match json::decode_value(example.as_bytes(), 512, Flags::default()) {
        Ok(Value::Array(permissions)) => !permissions.is_empty() && permissions.iter().all(is_permission),
        Ok(Value::Object(permissions)) => !permissions.is_empty() && permissions.values().all(is_permission),
        _ => false,
    }
}

fn is_permission(permission: &Value) -> bool {
    let Some((action, role)) = permission.as_str().and_then(|permission| permission.split_once("(\"")) else {
        return false;
    };
    let role = role.strip_suffix('\n').unwrap_or(role).strip_suffix("\")");
    ACTIONS.contains(&action) && role.is_some_and(|role| !role.is_empty() && !role.contains('"'))
}
