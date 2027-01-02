//! Values written as Rust.

use php_std::json::Flags;
use serde_json::Value;

use crate::subject;

/// A value inside `json!`.
pub fn json(value: &Value) -> String {
    match value {
        Value::Array(items) => format!("[{}]", items.iter().map(json).collect::<Vec<_>>().join(", ")),
        Value::Object(members) => map(members.iter().map(|(name, member)| (name.clone(), member))),
        Value::String(value) => string(value),
        _ => subject::encode(value, Flags::PRESERVE_ZERO_FRACTION),
    }
}

/// An object inside `json!`.
pub fn map<'a>(members: impl Iterator<Item = (String, &'a Value)>) -> String {
    let members: Vec<String> = members.map(|(name, member)| format!("{}: {}", string(&name), json(member))).collect();
    format!("{{{}}}", members.join(", "))
}

fn string(value: &str) -> String {
    let mut literal = String::from('"');
    for character in value.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            '\0' => literal.push_str("\\0"),
            '\u{1}'..='\u{1f}' | '\u{7f}' => literal.push_str(&format!("\\u{{{:02x}}}", u32::from(character))),
            _ => literal.push(character),
        }
    }
    literal.push('"');
    literal
}

/// A string of an example, escaped as `addslashes()` does.
pub fn slashed(value: &str) -> String {
    let mut literal = String::from('"');
    for character in value.chars() {
        match character {
            '\\' | '"' | '\'' => literal.extend(['\\', character]),
            '\0' => literal.push_str("\\0"),
            _ => literal.push(character),
        }
    }
    literal.push('"');
    literal
}
