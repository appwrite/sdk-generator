//! Values written as Swift.

use php_std::{Never, serialize::var_export};
use serde_json::Value;

/// A value, with a line for every member of a list or dictionary.
pub fn value(value: &Value, depth: usize) -> String {
    match value {
        Value::Array(items) if items.is_empty() => "[]".to_owned(),
        Value::Array(items) => lines(items.iter().map(|item| self::value(item, depth + 1)), depth),
        Value::Object(members) if members.is_empty() => "[:]".to_owned(),
        Value::Object(members) => lines(
            members.iter().map(|(name, member)| format!("{}: {}", string(name), self::value(member, depth + 1))),
            depth,
        ),
        Value::String(value) => string(value),
        Value::Bool(value) => value.to_string(),
        Value::Null => "nil".to_owned(),
        Value::Number(_) => php_std::value::to_string(value).unwrap_or_default(),
    }
}

/// A value on one line, with its type erased to `Any`.
pub fn erased(value: &Value) -> String {
    match value {
        Value::Array(items) if items.is_empty() => "[Any]()".to_owned(),
        Value::Array(items) => {
            format!("[{}] as [Any]", items.iter().map(erased).collect::<Vec<_>>().join(", "))
        }
        Value::Object(members) => {
            let members: Vec<String> =
                members.iter().map(|(name, member)| format!("{}: {}", string(name), erased(member))).collect();
            format!("[{}] as [String: Any]", members.join(", "))
        }
        Value::Null => "NSNull()".to_owned(),
        Value::Number(number) => match number.as_i64() {
            Some(integer) => integer.to_string(),
            None => {
                let float = php_std::Value::<Never>::from(number.as_f64().unwrap_or_default());
                String::from_utf8_lossy(&var_export(&float)).into_owned()
            }
        },
        value => self::value(value, 0),
    }
}

/// A string. A backslash would start an escape or an interpolation.
fn string(value: &str) -> String {
    let mut literal = String::from('"');
    for character in value.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            '\0'..='\u{1f}' => literal.push_str(&format!("\\u{{{:X}}}", u32::from(character))),
            _ => literal.push(character),
        }
    }
    literal.push('"');
    literal
}

/// The members of a list or dictionary. An example starts on a line that has
/// an indent already.
fn lines(members: impl Iterator<Item = String>, depth: usize) -> String {
    let indent = "    ".repeat(depth + 1);
    let members: Vec<String> = members.map(|member| format!("{indent}    {member}")).collect();
    format!("[\n{}\n{indent}]", members.join(",\n"))
}
