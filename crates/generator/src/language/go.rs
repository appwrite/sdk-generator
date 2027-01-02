mod files;

use php_std::{
    json::{self, Flags},
    string, value,
};
use serde_json::Value as Json;
use twig_rs::runtime::Params;
use utopia_openapi::model::{Kind, Operation};

use super::Language;
use crate::{
    Api, Endpoint, File, Filters, MethodType, Result, SchemaType, Subject, api, case, filters, node, pattern,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "bool", "error", "for", "func", "go", "if", "import", "make", "map", "nil", "package", "range", "return", "string",
    "struct", "type", "var", "default",
];

/// The example of a file.
const FILE: &str = r#"file.NewInputFile("/path/to/file.png", "file.png")"#;

/// An SDK in Go.
#[derive(Debug, Clone, Copy, Default)]
pub struct Go;

impl Language for Go {
    fn name(&self) -> &'static str {
        "Go"
    }

    fn files(&self) -> Vec<File> {
        files::files()
    }

    fn type_name(&self, subject: Subject<'_>, _api: &Api) -> Result<String> {
        Ok(type_name(subject))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => match type_name(subject).as_str() {
                    name @ ("[]int" | "[]float64") => format!("{name}{{0}}"),
                    "[]bool" => "[]bool{false}".to_owned(),
                    name => format!("{name}{{}}"),
                },
                SchemaType::Boolean => "false".to_owned(),
                SchemaType::File => FILE.to_owned(),
                SchemaType::Integer | SchemaType::Number => "0".to_owned(),
                SchemaType::Object => "map[string]interface{}{}".to_owned(),
                SchemaType::String => "\"\"".to_owned(),
            };
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => array_example(subject, &text),
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File => FILE.to_owned(),
            SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object => match decode(&text) {
                value @ (Json::Array(_) | Json::Object(_)) if value::array_len(&value) > 0 => literal(&value),
                _ => "map[string]interface{}{}".to_owned(),
            },
            SchemaType::String => format!("\"{text}\""),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn add_filters(&self, filters: &mut Filters) {
        filters.insert("godocComment", Params::new().req("value").opt("indent", 0), true, |_, arguments| {
            let indent = " ".repeat(usize::try_from(arguments.integer(1)).unwrap_or_default());
            Ok(comment(&arguments.text(0)?, &indent).into())
        });
        filters.insert(
            "propertyType",
            Params::new().req("property").req("spec").opt("generic", "map[string]interface{}"),
            false,
            |_, arguments| Ok(property_type(arguments.subject(0)?).into()),
        );
        filters.add("responsePropertyType", &["property", "spec"], |_, arguments| {
            let property = arguments.subject(0)?;
            let name = property_type(property);
            let scalar = matches!(name.as_str(), "string" | "bool" | "int" | "float64");
            Ok(if property.schema().nullable && scalar { format!("*{name}") } else { name }.into())
        });
        filters.insert(
            "returnType",
            Params::new().req("method").req("spec").req("namespace").opt("generic", "map[string]interface{}"),
            false,
            |api, arguments| Ok(return_type(arguments.operation(0)?, api).into()),
        );
        filters.add("goPackagePath", &["sdk"], |api, _| {
            let settings = &api.settings;
            let module = format!("{}{}", settings.parameter("gitRepoName"), major(settings.parameter("version")));
            Ok(match settings.parameter("gitUserName") {
                "" => module,
                user => format!("github.com/{user}/{module}"),
            }
            .into())
        });
        filters.add_safe("goJsonString", &["value"], |_, arguments| {
            let flags = Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE;
            let text = subject::encode(&node::to_json(arguments.value(0)), flags);
            Ok(subject::encode(&text.into(), flags).into())
        });
    }
}

impl Writer for Go {
    fn string(&self, value: &str) -> String {
        format!("\"{}\"", String::from_utf8_lossy(&string::addcslashes(value.as_bytes(), b"\"\\")))
    }

    fn call(&self, method: &str, arguments: &str) -> String {
        format!("query.{}({arguments})", case::upper_first(method))
    }

    fn values(&self, values: &str) -> String {
        format!("[]interface{{}}{{{values}}}")
    }

    fn delimiters(&self) -> (&'static str, &'static str) {
        ("[]string{", "}")
    }

    fn indent(&self) -> &'static str {
        "\t"
    }

    fn trailing_comma(&self) -> bool {
        true
    }
}

/// The type of a schema or parameter.
pub(super) fn type_name(subject: Subject<'_>) -> String {
    let description = match subject {
        Subject::Parameter(parameter) => &parameter.description,
        Subject::Schema(schema) => &schema.description,
    };
    let strings = subject.items().is_some_and(|items| matches!(items.kind, Kind::String(_)));
    if !strings && (description.contains("Collection attributes") || description.contains("List of attributes")) {
        return "[]map[string]any".to_owned();
    }

    if let Some(model) = subject.model() {
        let list = if subject.items().is_some() { "[]" } else { "" };
        return format!("{list}models.{}", case::pascal(&model));
    }
    match subject.schema_type() {
        SchemaType::Array if subject.is_nested_parameter() => "[][]interface{}".to_owned(),
        SchemaType::Array => {
            format!("[]{}", type_name(subject.items().unwrap_or_else(|| subject.schema()).into()))
        }
        SchemaType::Boolean => "bool".to_owned(),
        SchemaType::File => "file.InputFile".to_owned(),
        SchemaType::Integer => "int".to_owned(),
        SchemaType::Number => "float64".to_owned(),
        SchemaType::Object => "interface{}".to_owned(),
        SchemaType::String => "string".to_owned(),
    }
}

/// The type of a property, as written between the models.
fn property_type(property: Subject<'_>) -> String {
    type_name(property).replace("models.", "")
}

fn return_type(operation: &Operation, api: &Api) -> String {
    match api.method_type(operation) {
        Some(MethodType::WebAuth) => return "bool".to_owned(),
        Some(MethodType::Location) => return "[]byte".to_owned(),
        _ => {}
    }
    if operation.is_text(&api.specification) {
        return "string".to_owned();
    }
    if operation.is_stream() {
        return "client.Stream".to_owned();
    }
    match api::response_models(operation).as_slice() {
        [] => "interface{}".to_owned(),
        [model] => format!("models.{}", case::pascal(model)),
        _ => "models.Model".to_owned(),
    }
}

/// What the path of a module ends with from its second major version on.
fn major(version: &str) -> String {
    match pattern::captures(r"/^v?(\d+)/", version).and_then(|[major]| major.parse().ok()) {
        Some(major @ 2u64..) => format!("/v{major}"),
        _ => String::new(),
    }
}

fn comment(text: &str, indent: &str) -> String {
    let prefix = format!("{indent}// ");
    let lines: Vec<String> = filters::trim(text)
        .split('\n')
        .map(|line| match filters::trim(line) {
            "" => "//".to_owned(),
            line => format!("// {}", filters::wrap(line, 75, &prefix)),
        })
        .collect();
    lines.join(&format!("\n{indent}"))
}

fn array_example(subject: Subject<'_>, example: &str) -> String {
    if let Some(queries) = query::parse(example) {
        return Go.list(&queries, "\t\t");
    }
    let items = match decode(example) {
        Json::Array(items) => items.iter().map(literal).collect::<Vec<_>>().join(", "),
        _ => {
            let items = example.strip_prefix('[').unwrap_or(example);
            items.strip_suffix(']').unwrap_or(items).to_owned()
        }
    };
    format!("{}{{{items}}}", type_name(subject))
}

/// `json_decode()` into arrays, or null when it is not JSON.
fn decode(example: &str) -> Json {
    json::decode_value(example.as_bytes(), 512, Flags::default()).unwrap_or_default()
}

fn literal(value: &Json) -> String {
    match value {
        Json::Null => "nil".to_owned(),
        Json::Array(items) => {
            format!("[]interface{{}}{{{}}}", items.iter().map(literal).collect::<Vec<_>>().join(", "))
        }
        Json::Object(members) => {
            let members: Vec<String> = members
                .iter()
                .map(|(name, member)| {
                    let name = subject::encode(&name.as_str().into(), Flags::UNESCAPED_SLASHES);
                    format!("{name}: {}", literal(member))
                })
                .collect();
            format!("map[string]interface{{}}{{{}}}", members.join(", "))
        }
        _ => subject::encode(value, Flags::UNESCAPED_SLASHES),
    }
}
