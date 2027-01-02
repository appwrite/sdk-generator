use php_std::{
    json::{self, Flags},
    value,
};
use utopia_openapi::Specification;

use super::Language;
use crate::{
    Exclusions, File, Result, SchemaType, Scope, Subject,
    exclusions::{MethodExclusion, ServiceExclusion},
    subject,
};

/// Queries to the GraphQL API, as examples.
#[derive(Debug, Clone, Copy, Default)]
pub struct Graphql;

impl Language for Graphql {
    fn name(&self) -> &'static str {
        "GraphQL"
    }

    fn files(&self) -> Vec<File> {
        let mut file = File::new(
            Scope::Method,
            "docs/examples/{{service.name | caseLower}}/{{(method | methodName) | caseKebab}}.md",
            "graphql/docs/example.md.twig",
        );
        file.exclude = Exclusions {
            services: vec![ServiceExclusion { name: Some("graphql".to_owned()), ..Default::default() }],
            methods: vec![MethodExclusion { kind: Some("webAuth".to_owned()), ..Default::default() }],
            ..Default::default()
        };
        vec![file]
    }

    fn type_name(&self, subject: Subject<'_>, _specification: &Specification) -> Result<String> {
        Ok(type_name(subject))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]",
                SchemaType::Boolean => "false",
                SchemaType::File => "null",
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
            SchemaType::Object if text == "{}" => "\"{}\"".to_owned(),
            SchemaType::Object => {
                let decoded = json::decode_value(text.as_bytes(), 512, Flags::default()).unwrap_or_default();
                format!("\"{}\"", subject::encode(&decoded, Flags::UNESCAPED_SLASHES).replace('"', "\\\""))
            }
            SchemaType::String => format!("\"{text}\""),
        }
    }
}

fn type_name(subject: Subject<'_>) -> String {
    let name = match subject.schema_type() {
        SchemaType::Array => {
            format!("[{}]", type_name(subject.items().unwrap_or_else(|| subject.schema()).into()))
        }
        SchemaType::Boolean => "Boolean".to_owned(),
        SchemaType::File => "InputFile".to_owned(),
        SchemaType::Integer => "Int".to_owned(),
        SchemaType::Number => "Float".to_owned(),
        SchemaType::Object => "JSON".to_owned(),
        SchemaType::String => "String".to_owned(),
    };
    let required = matches!(subject, Subject::Parameter(parameter) if parameter.required);
    if required { format!("{name}!") } else { name }
}
