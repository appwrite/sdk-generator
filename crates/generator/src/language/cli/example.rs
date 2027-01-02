//! Examples of commands, with values a shell takes as they are.

use php_std::{
    Array, ArrayKey, Value,
    json::{self, Flags},
};
use serde_json::Value as Json;
use utopia_openapi::model::Operation;

use super::{
    command,
    flag::{self, Kind, QueryFlags},
};
use crate::{Api, Endpoint, MethodType, SchemaType, Subject, node, pattern};

/// The flags of an example of a method.
pub fn arguments(api: &Api, method: &Operation) -> Vec<String> {
    let parameters = api.parameters(method);
    let mut arguments = Vec::new();
    for parameter in parameters.iter().filter(|parameter| parameter.required) {
        let subject = Subject::from(parameter);
        let flag = flag::name(&parameter.name);
        if let Some(schema) = subject.items() {
            let items = items(&subject.schema().example);
            arguments.extend(items.into_iter().map(|item| format!("--{flag} {}", value(schema.into(), item))));
        } else {
            let separator = if Kind::of(subject) == Kind::Bool { '=' } else { ' ' };
            arguments.push(format!("--{flag}{separator}{}", value(subject, Value::Null)));
        }
    }
    if QueryFlags::of(&method.method_name(), &parameters).pagination {
        arguments.push("--limit 25".to_owned());
    }
    if command::method_type(method) == Some(MethodType::Location) {
        arguments.push("--destination ./download".to_owned());
    }
    arguments
}

/// An example of a value, or the one of its schema when it is null.
pub fn value(subject: Subject<'_>, example: Value) -> String {
    let schema_type = subject.schema_type();
    let mut example = if matches!(example, Value::Null) { plain(&subject.schema().example) } else { example };
    if matches!(schema_type, SchemaType::Array | SchemaType::Object)
        && let Value::Str(text) = &example
        && let Some(decoded) = decode(text.as_bytes())
    {
        example = decoded;
    }

    let example = match (schema_type, example) {
        (SchemaType::File, _) => "path/to/file.png".into(),
        (SchemaType::Array, Value::Null) => Value::Array(Array::new()),
        (SchemaType::Boolean, Value::Null) => false.into(),
        (SchemaType::Integer | SchemaType::Number, Value::Null) => 1.into(),
        (SchemaType::Object, Value::Null) => {
            Value::Object(Array::from_entries([(ArrayKey::from("key"), "value".into())], None))
        }
        (SchemaType::Object, Value::Array(members)) => Value::Object(members),
        (SchemaType::String, Value::Null) => match subject.enum_schema().values.first().map(plain) {
            None | Some(Value::Null) => "<VALUE>".into(),
            Some(first) => first,
        },
        (_, example) => example,
    };
    quote(&example)
}

/// The items of the example of a list, or null for the example of their
/// schema.
fn items(example: &Json) -> Vec<Value> {
    let example = match example {
        Json::String(text) => decode(text.as_bytes()).unwrap_or_default(),
        _ => plain(example),
    };
    match example {
        Value::Array(items) if !items.is_empty() => items.values().cloned().collect(),
        _ => vec![Value::Null],
    }
}

/// A value of the document, in which PHP has lists and arrays but no objects.
fn plain(value: &Json) -> Value {
    Value::from_json(&node::to_json(&node::json(value)))
}

/// `json_decode()`, which keeps an object apart from a list, even an empty one.
fn decode(text: &[u8]) -> Option<Value> {
    json::decode(text, Some(false), 512, Flags::default()).ok()
}

fn quote(value: &Value) -> String {
    let flags = Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE;
    let text = match value {
        Value::Str(text) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
        _ => json::encode(value, flags, 512).unwrap_or_default(),
    };
    if !text.is_empty() && !pattern::matches(r"/[^A-Za-z0-9_@%+=:,\.\/-]/", &text) {
        return text;
    }
    format!("'{}'", text.replace('\'', r#"'"'"'"#))
}
