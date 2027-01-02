use php_std::json::{self, Flags};
use serde_json::Value;

use crate::pattern;

/// A permission whose parts can go between quotes in every language.
const PERMISSION: &str = r#"/^(read|update|delete|write)\("([a-z]+(?::[^"'\\$`\p{Cc}\x{2028}\x{2029}]+)?)"\)$/Du"#;

/// A permission of an example, such as `read("team:abc/owner")`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    /// What it allows.
    pub action: String,
    /// Whom it allows it, such as `team`.
    pub role: String,
    /// The ID of the user or team.
    pub id: Option<String>,
    /// The role in the team, or the state of the user.
    pub dimension: Option<String>,
}

impl Permission {
    fn parse(permission: &Value) -> Option<Self> {
        let [action, role] = pattern::captures(PERMISSION, permission.as_str()?)?;
        let (role, id) = role.split_once(':').map_or((role.as_str(), None), |(role, id)| (role, Some(id)));
        let (id, dimension) = match id.and_then(|id| id.split_once('/')) {
            Some((id, dimension)) => (Some(id), Some(dimension)),
            None => (id, None),
        };
        Some(Self { action, role: role.to_owned(), id: id.map(str::to_owned), dimension: dimension.map(str::to_owned) })
    }

    /// What the helper of the role takes.
    pub fn arguments(&self) -> impl Iterator<Item = &String> {
        self.id.iter().chain(&self.dimension)
    }
}

/// The permissions of an example, such as `["read(\"any\")"]`, or nothing when
/// it holds anything else.
pub fn parse(example: &str) -> Option<Vec<Permission>> {
    match json::decode_value(example.as_bytes(), 512, Flags::default()).ok()? {
        Value::Array(items) if !items.is_empty() => items.iter().map(Permission::parse).collect(),
        Value::Object(items) if !items.is_empty() => items.values().map(Permission::parse).collect(),
        _ => None,
    }
}
