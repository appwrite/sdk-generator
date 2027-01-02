mod files;

use php_std::{json::Flags, value};
use serde_json::Value as Json;

use super::{Language, quoted};
use crate::{
    Api, File, Filters, Result, SchemaType, Subject, case,
    filters::WHITESPACE,
    node, pattern, permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "BEGIN", "END", "alias", "and", "begin", "break", "case", "class", "def", "defined?", "do", "else", "module",
    "next", "nil", "not", "or", "redo", "rescue", "retry", "return", "self", "super", "then", "elsif", "end", "false",
    "ensure", "for", "if", "true", "undef", "unless", "until", "when", "while", "path",
];

const FILE: &str = "InputFile.from_path('dir/file.png')";

/// An SDK in Ruby.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ruby;

impl Ruby {
    /// What a model holds when a response leaves out a property.
    fn default_literal(self, subject: Subject<'_>) -> String {
        let default = node::to_json(&node::json(&self.model_default(subject, true)));
        match &default {
            Json::Array(items) if items.is_empty() && subject.schema_type() == SchemaType::Object => "{}".to_owned(),
            _ => literal(&default),
        }
    }
}

impl Language for Ruby {
    fn name(&self) -> &'static str {
        "Ruby"
    }

    fn files(&self) -> Vec<File> {
        files::all()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        let schema_type = subject.schema_type();
        if schema_type != SchemaType::Array {
            if api.uses_enum_type(subject) {
                return Ok(case::upper_first(&api.enum_type(subject)));
            }
            if let Some(model) = subject.model() {
                return Ok(case::pascal(&model));
            }
        }
        Ok(match schema_type {
            SchemaType::Array => "Array",
            SchemaType::Boolean => "",
            SchemaType::File => "file",
            SchemaType::Integer => "Integer",
            SchemaType::Number => "Float",
            SchemaType::Object => "Hash",
            SchemaType::String => "String",
        }
        .to_owned())
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]",
                SchemaType::Boolean | SchemaType::Integer | SchemaType::Number => "nil",
                SchemaType::File => FILE,
                SchemaType::Object => "{}",
                SchemaType::String if subject.omits_example() => "nil",
                SchemaType::String => "''",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    format!("[{}]", permission::calls(&permissions, "", ".", '\'', str::to_owned))
                } else if let Some(queries) = query::parse(&text) {
                    self.list(&queries, "    ")
                } else {
                    text
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File => FILE.to_owned(),
            SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object => match subject::decode(&text) {
                value @ (Json::Array(_) | Json::Object(_)) => hash_example(&value, 0),
                _ => "{}".to_owned(),
            },
            SchemaType::String => quoted(&text),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn add_filters(&self, filters: &mut Filters) {
        let language = *self;
        filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::constant(&arguments.text(0)?).into()));
        filters.add_safe("rubyDefault", &["property"], move |_, arguments| {
            Ok(language.default_literal(arguments.subject(0)?).into())
        });
        filters.add("rtrimLines", &["value"], |_, arguments| {
            let value = arguments.text(0)?.replace("\r\n", "\n");
            let lines: Vec<&str> = value.split('\n').map(|line| line.trim_end_matches(WHITESPACE)).collect();
            Ok(lines.join("\n").into())
        });
        filters.add("enumExample", &["param"], move |_, arguments| {
            let member = |name: &str, key: &str| format!("{name}::{}", case::constant(key));
            Ok(language.enum_example(arguments.subject(0)?, &member).into())
        });
    }
}

impl Writer for Ruby {
    fn string(&self, value: &str) -> String {
        quoted(value)
    }

    fn call(&self, method: &str, arguments: &str) -> String {
        format!("Query.{}({arguments})", case::lower(&pattern::replace("/(?<!^)[A-Z]/", "_$0", method)))
    }
}

/// An example of a hash, with a line for every pair. A list becomes a hash
/// with its indexes as keys.
fn hash_example(value: &Json, level: usize) -> String {
    let item = |value: &Json| match value {
        Json::Array(_) | Json::Object(_) => hash_example(value, level + 1),
        Json::Bool(value) => value.to_string(),
        Json::Null => "nil".to_owned(),
        Json::Number(_) => value::to_string(value).unwrap_or_default(),
        Json::String(value) => quoted(value),
    };
    let inner = "  ".repeat(level + 4);
    let pairs: Vec<String> = match value {
        Json::Object(members) => {
            members.iter().map(|(name, member)| format!("{inner}\"{name}\" => {}", item(member))).collect()
        }
        _ => value::array_values(value)
            .enumerate()
            .map(|(index, member)| format!("{inner}\"{index}\" => {}", item(member)))
            .collect(),
    };
    if pairs.is_empty() {
        return "{}".to_owned();
    }
    format!("{{\n{}\n{}}}", pairs.join(",\n"), "  ".repeat(level + 2))
}

/// A value on one line.
fn literal(value: &Json) -> String {
    match value {
        Json::Array(items) => format!("[{}]", items.iter().map(literal).collect::<Vec<_>>().join(", ")),
        Json::Null => "nil".to_owned(),
        Json::Object(members) => {
            let pairs: Vec<String> =
                members.iter().map(|(name, member)| format!("{} => {}", string(name), literal(member))).collect();
            format!("{{ {} }}", pairs.join(", "))
        }
        Json::String(value) => string(value),
        Json::Bool(_) | Json::Number(_) => subject::encode(value, Flags::default()),
    }
}

/// A string in double quotes, in which `#{` would start an interpolation.
fn string(value: &str) -> String {
    subject::encode(&Json::from(value), Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE).replace('#', r"\#")
}
