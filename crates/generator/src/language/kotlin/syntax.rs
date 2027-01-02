use php_std::{string, value};
use serde_json::Value;

use crate::{
    SchemaType, Subject, permission,
    query::{self, Writer},
    subject,
};

/// The language of an example.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Syntax {
    Java,
    Kotlin,
}

impl Syntax {
    /// The example of a value.
    pub fn example(self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => self.values(""),
                SchemaType::Boolean => "false".to_owned(),
                SchemaType::File => "InputFile.fromPath(\"file.png\")".to_owned(),
                SchemaType::Integer | SchemaType::Number => self.number("0", schema_type),
                SchemaType::Object => self.any_map().to_owned(),
                SchemaType::String if subject.omits_example() => "null".to_owned(),
                SchemaType::String => "\"\"".to_owned(),
            };
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    self.values(&permission::calls(&permissions, "", ".", '"', str::to_owned))
                } else if let Some(queries) = query::parse(&text) {
                    self.list(&queries, "    ")
                } else {
                    match self.items(&subject::decode(&text), leaf_type(subject)) {
                        items if !items.is_empty() => self.values(&items),
                        _ => {
                            let items = text.strip_prefix('[').unwrap_or(&text);
                            self.values(items.strip_suffix(']').unwrap_or(items))
                        }
                    }
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File => text,
            SchemaType::Integer | SchemaType::Number => self.number(&text, schema_type),
            SchemaType::Object => match subject::decode(&text) {
                decoded if value::array_len(&decoded) > 0 => self.map(&decoded, 0),
                _ => self.any_map().to_owned(),
            },
            SchemaType::String => self.string_literal(&text),
        }
    }

    /// A number in the type of its schema. Integers are `Long` and numbers
    /// `Double`: Java turns an `int` into neither, Kotlin not into a `Double`.
    pub fn number(self, number: &str, schema_type: SchemaType) -> String {
        let suffix = if schema_type == SchemaType::Integer {
            if self == Self::Java { "L" } else { "" }
        } else if value::numeric_str(number).is_some() && !number.contains(['.', 'e', 'E']) {
            ".0"
        } else {
            ""
        };
        format!("{number}{suffix}")
    }

    /// A string. Kotlin fills in a `$`, so it is escaped there.
    pub fn string_literal(self, value: &str) -> String {
        let escaped = value.replace('\\', r"\\").replace('"', "\\\"").replace('\n', r"\n");
        match self {
            Self::Java => format!("\"{escaped}\""),
            Self::Kotlin => format!("\"{}\"", escaped.replace('$', r"\$")),
        }
    }

    /// A map that stands for any other.
    fn any_map(self) -> &'static str {
        match self {
            Self::Java => "Map.of(\"a\", \"b\")",
            Self::Kotlin => "mapOf( \"a\" to \"b\" )",
        }
    }

    /// A map with a line for every entry.
    fn map(self, value: &Value, level: usize) -> String {
        let (open, separator) = match self {
            Self::Java => ("Map.of(", ","),
            Self::Kotlin => ("mapOf(", " to"),
        };
        let indent = "    ".repeat(level + 1);
        let lines: Vec<String> = entries(value)
            .into_iter()
            .map(|(name, item)| {
                let item = match item {
                    Value::Object(_) => self.map(item, level + 1),
                    _ => self.item(item, None),
                };
                format!("{indent}    {}{separator} {item}", self.string_literal(&name))
            })
            .collect();
        format!("{open}\n{}\n{indent})", lines.join(",\n"))
    }

    /// What a list holds, separated by commas.
    fn items(self, value: &Value, leaf: Option<SchemaType>) -> String {
        let items: Vec<String> = match value {
            Value::Array(_) | Value::Object(_) => {
                value::array_values(value).map(|item| self.item(item, leaf)).collect()
            }
            _ => Vec::new(),
        };
        items.join(", ")
    }

    fn item(self, item: &Value, leaf: Option<SchemaType>) -> String {
        match (item, leaf) {
            (Value::Null | Value::Bool(_), _) => item.to_string(),
            (Value::String(text), _) => self.string_literal(text),
            (Value::Array(_), _) => self.values(&self.items(item, leaf)),
            (Value::Object(_), _) => self.map(item, 0),
            (Value::Number(_), Some(leaf @ (SchemaType::Integer | SchemaType::Number))) => {
                self.number(&value::to_string(item).unwrap_or_default(), leaf)
            }
            (Value::Number(_), _) => value::to_string(item).unwrap_or_default(),
        }
    }
}

impl Writer for Syntax {
    fn string(&self, value: &str) -> String {
        let characters: &[u8] = if *self == Self::Java { b"\"\\" } else { b"\"\\$" };
        format!("\"{}\"", String::from_utf8_lossy(&string::addcslashes(value.as_bytes(), characters)))
    }

    fn values(&self, values: &str) -> String {
        let (open, close) = self.delimiters();
        format!("{open}{values}{close}")
    }

    fn delimiters(&self) -> (&'static str, &'static str) {
        match self {
            Self::Java => ("List.of(", ")"),
            Self::Kotlin => ("listOf(", ")"),
        }
    }
}

/// The entries of an array of PHP, where a list has its positions as keys.
pub fn entries(value: &Value) -> Vec<(String, &Value)> {
    match value {
        Value::Array(items) => items.iter().enumerate().map(|(index, item)| (index.to_string(), item)).collect(),
        Value::Object(members) => members.iter().map(|(name, member)| (name.clone(), member)).collect(),
        _ => Vec::new(),
    }
}

/// The type of what is in a list, however many lists are in between.
fn leaf_type(subject: Subject<'_>) -> Option<SchemaType> {
    let mut items = Subject::from(subject.items()?);
    while let Some(inner) = items.items() {
        items = inner.into();
    }
    Some(items.schema_type())
}
