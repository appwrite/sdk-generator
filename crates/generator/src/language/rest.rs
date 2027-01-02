use php_std::{
    json::{self, Flags},
    value,
};
use utopia_openapi::Specification;

use super::Language;
use crate::{Error, File, Result, SchemaType, Scope, Subject, case, subject};

/// Requests to the REST API, as examples.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rest;

impl Language for Rest {
    fn name(&self) -> &'static str {
        "REST"
    }

    fn files(&self) -> Vec<File> {
        vec![File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "rest/docs/example.md.twig",
        )]
    }

    fn type_name(&self, _subject: Subject<'_>, _specification: &Specification) -> Result<String> {
        Err(Error::Specification("The REST examples have no types".to_owned()))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]",
                SchemaType::Boolean => "false",
                SchemaType::File => {
                    "cf 94 84 24 8d c4 91 10 0f dc 54 26 6c 8e 4b bc e8 ee 55 94 29 e7 94 89 19 26 28 01 26 29 3f 16..."
                }
                SchemaType::Integer | SchemaType::Number => "0",
                SchemaType::Object => "{}",
                SchemaType::String => "\"\"",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array | SchemaType::File | SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::Object if text == "{}" => text,
            SchemaType::Object => {
                let decoded = json::decode_value(text.as_bytes(), 512, Flags::default()).unwrap_or_default();
                let formatted = subject::encode(&decoded, Flags::PRETTY_PRINT | Flags::UNESCAPED_SLASHES);
                if formatted.is_empty() || formatted == "0" {
                    return text;
                }
                let formatted = case::replace("/^    /m", "  ", &formatted);
                case::replace(r"/\n(?=[^}]*}$)/", "\n  ", &formatted)
            }
            SchemaType::String => format!("\"{text}\""),
        }
    }

    /// A request for a stream only differs in its `Accept` header.
    fn supports_streams(&self) -> bool {
        true
    }
}
