//! Values written as JavaScript, in the shape Prettier gives them.

use php_std::{json::Flags, mb};
use serde_json::{Map, Value};

use super::layout::{WIDTH, indent, width};
use crate::{pattern, subject};

/// A string, in the quotes Prettier picks. Control characters are escaped: a
/// line break would end the string.
pub fn string(value: &str) -> String {
    let quote = if value.contains('\'') && !value.contains('"') { '"' } else { '\'' };
    let mut literal = String::from(quote);
    for character in value.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            '\u{b}' => literal.push_str("\\v"),
            '\u{c}' => literal.push_str("\\f"),
            '\u{8}' => literal.push_str("\\b"),
            '\u{2028}' => literal.push_str("\\u2028"),
            '\u{2029}' => literal.push_str("\\u2029"),
            // Not `\0`, which would start an octal escape before a digit.
            '\0'..='\u{1f}' | '\u{7f}' => literal.push_str(&format!("\\x{:02X}", u32::from(character))),
            '\'' if quote == '\'' => literal.push_str("\\'"),
            _ => literal.push(character),
        }
    }
    literal.push(quote);
    literal
}

/// A key of an object, which has quotes only when it needs them.
pub fn key(value: &str) -> String {
    if pattern::matches("/^[A-Za-z_$][A-Za-z0-9_$]*$/", value) { value.to_owned() } else { string(value) }
}

/// A value on one line.
pub fn inline(value: &Value) -> String {
    match value {
        Value::Object(members) if members.is_empty() => "{}".to_owned(),
        Value::Object(members) => {
            let members: Vec<String> =
                members.iter().map(|(name, member)| format!("{}: {}", key(name), inline(member))).collect();
            format!("{{ {} }}", members.join(", "))
        }
        Value::Array(items) => format!("[{}]", items.iter().map(inline).collect::<Vec<_>>().join(", ")),
        Value::String(value) => string(value),
        _ => subject::encode(value, Flags::default()),
    }
}

/// A value that breaks over lines when it does not fit. `used` is the width of
/// what its first line already holds after the indent.
pub fn fitted(value: &Value, level: usize, used: usize) -> String {
    let literal = inline(value);
    if level + used + columns(&literal) < WIDTH {
        return literal;
    }

    let padding = indent(level + 4);
    let closing = indent(level);
    match value {
        Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_number) => {
            let mut lines: Vec<String> = Vec::new();
            let mut line = String::new();
            for item in items {
                let item = format!("{},", inline(item));
                if line.is_empty() {
                    line = item;
                } else if columns(&padding) + columns(&line) + 1 + columns(&item) > WIDTH {
                    lines.push(format!("{padding}{line}"));
                    line = item;
                } else {
                    line = format!("{line} {item}");
                }
            }
            lines.push(format!("{padding}{line}"));
            format!("[\n{}\n{closing}]", lines.join("\n"))
        }
        Value::Array(items) if !items.is_empty() => {
            let items: Vec<String> =
                items.iter().map(|item| format!("{padding}{},", fitted(item, level + 4, 0))).collect();
            format!("[\n{}\n{closing}]", items.join("\n"))
        }
        Value::Object(members) if !members.is_empty() => {
            let members: Vec<String> = members
                .iter()
                .map(|(name, member)| {
                    let name = key(name);
                    format!("{padding}{name}: {},", fitted(member, level + 4, columns(&name) + 2))
                })
                .collect();
            format!("{{\n{}\n{closing}}}", members.join("\n"))
        }
        _ => literal,
    }
}

/// An example of an object, with a line for every member. `prefix` is the
/// width of the key before it, so that a list breaks where its line ends.
pub fn example(value: &Value, depth: usize, prefix: usize) -> String {
    match value {
        Value::Array(items) if !items.is_empty() => array_example(items, depth, prefix),
        Value::Array(_) => "[]".to_owned(),
        Value::Object(members) => object_example(members, depth),
        Value::String(value) => string(value),
        Value::Null => "null".to_owned(),
        Value::Bool(value) => value.to_string(),
        Value::Number(_) => php_std::value::to_string(value).unwrap_or_default(),
    }
}

fn array_example(items: &[Value], depth: usize, prefix: usize) -> String {
    let padding = indent(depth * 4);
    let rendered: Vec<String> = items.iter().map(|item| example(item, depth + 1, 0)).collect();

    // Prettier always breaks a list of several lists or objects.
    let composite = items.len() > 1 && items.iter().all(|item| item.is_array() || item.is_object());
    let inline = format!("[{}]", rendered.join(", "));
    if !composite && !inline.contains('\n') && prefix + width(&padding) + width(&inline) <= WIDTH {
        return inline;
    }

    let lines: String = rendered.iter().map(|item| format!("{padding}{item},\n")).collect();
    format!("[\n{lines}{}]", indent((depth - 1) * 4))
}

fn object_example(members: &Map<String, Value>, depth: usize) -> String {
    if members.is_empty() {
        return "{}".to_owned();
    }
    let padding = indent(depth * 4);
    let lines: String = members
        .iter()
        .map(|(name, member)| {
            let name = key(name);
            format!("{padding}{name}: {},\n", example(member, depth + 1, width(&name) + 2))
        })
        .collect();
    format!("{{\n{lines}{}}}", indent((depth - 1) * 4))
}

/// `mb_strwidth()`, in which East Asian characters take two columns.
pub fn columns(value: &str) -> usize {
    if value.is_ascii() {
        return value.len();
    }
    let mut buffer = [0; 4];
    value
        .chars()
        .map(|character| {
            let character = character.encode_utf8(&mut buffer).as_bytes();
            if mb::mb_strimwidth(character, 1).as_ref() == character { 1 } else { 2 }
        })
        .sum()
}
