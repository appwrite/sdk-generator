//! Values written as C#.

use php_std::{
    Array, Never,
    json::{self, Flags},
    types::KeyRef,
};
use serde_json::Value as Json;

use crate::node;

type Value = php_std::Value<Never>;

/// The default of a property. An empty object is the same as an empty list, so
/// `object` says which of them it is.
pub fn default(value: &Json, object: bool) -> String {
    match Value::from_json(&node::to_json(&node::json(value))) {
        Value::Array(entries) if object => dictionary(&entries),
        value => inline(&value),
    }
}

/// A list that holds objects as a list of dictionaries, or nothing for any
/// other example. A dictionary takes every key, such as `$id` or `class`, which
/// a member of an anonymous object could not be called.
pub fn objects(example: &str) -> Option<String> {
    let Value::Array(items) = decode(example, false)? else { return None };
    if !items.values().any(|item| matches!(item, Value::Object(_))) {
        return None;
    }

    let items: Vec<String> = items
        .values()
        .map(|item| match item {
            Value::Object(entries) if !entries.is_empty() => {
                let entries: Vec<String> = pairs(entries).map(|pair| format!("            {pair}")).collect();
                format!("        new Dictionary<string, object>\n        {{\n{}\n        }}", entries.join(",\n"))
            }
            item => format!("        {}", inline(item)),
        })
        .collect();
    Some(format!("new List<object>\n    {{\n{}\n    }}", items.join(",\n")))
}

/// An example of an object as an anonymous object, or nothing when it holds
/// nothing.
pub fn anonymous(example: &str) -> Option<String> {
    match decode(example, true)? {
        Value::Array(members) if !members.is_empty() => Some(members_at(&members, 1)),
        _ => None,
    }
}

fn members_at(members: &Array<Never>, level: usize) -> String {
    let members: Vec<String> =
        members.iter().map(|(name, value)| format!("{} = {}", key(name), member(value, level + 2))).collect();
    if let [member] = members.as_slice() {
        return format!("{{ {} }}", member.trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0']));
    }
    let indent = "    ".repeat(level);
    let members: Vec<String> = members.iter().map(|member| format!("{indent}    {member}")).collect();
    format!("{{\n{}\n{indent}}}", members.join(",\n"))
}

fn member(value: &Value, level: usize) -> String {
    match value {
        Value::Str(text) => format!("\"{}\"", String::from_utf8_lossy(text.as_bytes())),
        Value::Bool(value) => value.to_string(),
        Value::Int(_) | Value::Float(_) => text(value),
        Value::Array(items) if items.is_list() && !items.is_empty() => {
            let items: Vec<String> = items.values().map(|item| member(item, level)).collect();
            format!("new[] {{ {} }}", items.join(", "))
        }
        Value::Array(members) => members_at(members, level),
        Value::Null | Value::Object(_) | Value::Ext(_) => "null".to_owned(),
    }
}

fn inline(value: &Value) -> String {
    match value {
        Value::Array(items) if items.is_empty() => "new List<object>()".to_owned(),
        Value::Array(items) if items.is_list() => {
            format!("new List<object> {{ {} }}", items.values().map(inline).collect::<Vec<_>>().join(", "))
        }
        Value::Array(entries) | Value::Object(entries) => dictionary(entries),
        _ => {
            let flags = Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE | Flags::PRESERVE_ZERO_FRACTION;
            json::encode(value, flags, 512).unwrap_or_default()
        }
    }
}

fn dictionary(entries: &Array<Never>) -> String {
    if entries.is_empty() {
        return "new Dictionary<string, object>()".to_owned();
    }
    format!("new Dictionary<string, object> {{ {} }}", pairs(entries).collect::<Vec<_>>().join(", "))
}

fn pairs(entries: &Array<Never>) -> impl Iterator<Item = String> {
    entries.iter().map(|(name, value)| {
        let name = Value::from(key(name).as_str());
        format!("{{ {}, {} }}", inline(&name), inline(value))
    })
}

fn key(key: KeyRef<'_>) -> String {
    match key {
        KeyRef::Int(index) => index.to_string(),
        KeyRef::Str(name) => String::from_utf8_lossy(name).into_owned(),
    }
}

fn text(value: &Value) -> String {
    value.to_php_string().map(|text| String::from_utf8_lossy(text.as_bytes()).into_owned()).unwrap_or_default()
}

fn decode(example: &str, associative: bool) -> Option<Value> {
    json::decode(example.as_bytes(), Some(associative), 512, Flags::default()).ok()
}
