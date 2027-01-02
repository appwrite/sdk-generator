mod files;

use php_std::value;
use serde_json::Value as Json;
use twig_rs::{Value, runtime::Params};
use utopia_openapi::{
    Specification,
    model::{Operation, Schema, SecuritySchemeType, Shared},
};

use super::{Language, quoted};
use crate::{
    Api, Endpoint, File, Filters, MethodType, Node, Result, SchemaType, Subject,
    api::{self, object},
    case,
    node::{self, list},
    permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "__halt_compiler",
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "final",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "namespace",
    "new",
    "or",
    "print",
    "private",
    "protected",
    "public",
    "require",
    "require_once",
    "return",
    "static",
    "switch",
    "throw",
    "trait",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "path",
];

const FILE: &str = "InputFile::withPath('file.png')";

/// An SDK in PHP.
#[derive(Debug, Clone, Copy, Default)]
pub struct Php;

impl Php {
    fn class(self, name: &str) -> String {
        let name = case::pascal(name);
        let found = self.overrides().iter().find(|(reserved, _)| *reserved == name);
        found.map_or(name, |(_, replacement)| (*replacement).to_owned())
    }

    fn type_of(self, subject: Subject<'_>, api: &Api) -> String {
        if subject.items().is_some() {
            return "array".to_owned();
        }
        if api.uses_enum_type(subject) {
            return self.class(&api.enum_type(subject));
        }
        if let Some(model) = subject.model() {
            return self.class(&model);
        }
        match subject.schema_type() {
            SchemaType::Array | SchemaType::Object => "array",
            SchemaType::Boolean => "bool",
            SchemaType::File => "InputFile",
            SchemaType::Integer => "int",
            SchemaType::Number => "float",
            SchemaType::String => "string",
        }
        .to_owned()
    }

    /// The classes of the models a response can hold, with their namespace.
    fn response_classes(self, operation: &Operation, api: &Api) -> Vec<String> {
        let title = &api.specification.info.title;
        let namespace = namespace(api.settings.language.get("namespace").unwrap_or(title), "\\");
        api::response_models(operation)
            .iter()
            .map(|model| format!("\\{namespace}\\Models\\{}", self.class(model)))
            .collect()
    }

    fn return_type(self, operation: &Operation, api: &Api) -> String {
        if operation.is_stream() {
            return "EventStream".to_owned();
        }
        if (operation.responses.len() == 1 && operation.responses.contains_key("204"))
            || operation.is_text(&api.specification)
            || matches!(api.method_type(operation), Some(MethodType::Location | MethodType::WebAuth))
        {
            return "string".to_owned();
        }
        let classes = self.response_classes(operation, api);
        if classes.is_empty() { "array".to_owned() } else { classes.join("|") }
    }

    /// The parameters in the signature of a method.
    fn signature(self, operation: &Operation, api: &Api) -> String {
        let mut parameters: Vec<String> = api
            .parameters(operation)
            .iter()
            .map(|parameter| {
                let subject = Subject::from(parameter);
                let nullable = if !parameter.required || subject.schema().nullable { "?" } else { "" };
                let name = self.escape_keyword(&case::identifier(&parameter.name));
                let default = if parameter.required { "" } else { " = null" };
                format!("{nullable}{} ${name}{default}", self.type_of(subject, api))
            })
            .collect();
        if operation.request_body.as_ref().is_some_and(|body| body.content.contains_key("multipart/form-data")) {
            parameters.push("?callable $onProgress = null".to_owned());
        }
        parameters.join(", ")
    }
}

impl Language for Php {
    fn name(&self) -> &'static str {
        "PHP"
    }

    fn files(&self) -> Vec<File> {
        files::all()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(self.type_of(subject, api))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array | SchemaType::Object => "[]",
                SchemaType::Boolean | SchemaType::Integer | SchemaType::Number => "null",
                SchemaType::File => FILE,
                SchemaType::String if subject.omits_example() => "null",
                SchemaType::String => "''",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    format!("[{}]", permission::calls(&permissions, "", "::", '"', str::to_owned))
                } else if let Some(queries) = query::parse(&text) {
                    self.list(&queries, "    ")
                } else {
                    match subject::decode(&text) {
                        value @ (Json::Array(_) | Json::Object(_)) => array_example(&value, 0),
                        _ => text,
                    }
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File => FILE.to_owned(),
            SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object => match subject::decode(&text) {
                value @ (Json::Array(_) | Json::Object(_)) => array_example(&value, 0),
                _ => "[]".to_owned(),
            },
            SchemaType::String => format!("'{text}'"),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn overrides(&self) -> &'static [(&'static str, &'static str)] {
        &[("Function", "FunctionModel")]
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn add_filters(&self, filters: &mut Filters) {
        let language = *self;
        filters.insert(
            "getReturn",
            Params::new().req("value").opt("spec", Value::Null),
            false,
            move |api, arguments| Ok(language.return_type(arguments.operation(0)?, api).into()),
        );
        filters.insert(
            "getResponseModels",
            Params::new().req("value").opt("spec", Value::Null),
            false,
            move |api, arguments| Ok(list(language.response_classes(arguments.operation(0)?, api), Value::from)),
        );
        filters.insert(
            "mockDefinitionPayload",
            Params::new().req("definitionName").req("spec").opt("indentLevel", 2),
            true,
            |api, arguments| {
                let level = usize::try_from(arguments.integer(2)).unwrap_or_default();
                Ok(model_payload(&arguments.text(0)?, api, level).into())
            },
        );
        filters.add("methodParameters", &["value"], move |api, arguments| {
            Ok(language.signature(arguments.operation(0)?, api).into())
        });
        filters
            .add_safe("phpLiteral", &["value"], |_, arguments| Ok(literal(&node::to_json(arguments.value(0))).into()));
        filters.add("caseEnumKey", &["value"], move |_, arguments| {
            let name = arguments.text(0)?;
            let found = language.overrides().iter().find(|(reserved, _)| *reserved == name);
            Ok(constant(found.map_or(&name, |(_, replacement)| replacement)).into())
        });
        filters.add("hasBearerAuth", &["headers"], |_, arguments| {
            let found = arguments.array(0)?.values().filter_map(Node::of).any(|node| {
                matches!(node, Node::SecurityScheme(scheme)
                    if scheme.kind == SecuritySchemeType::Http && scheme.scheme.as_deref() == Some("bearer"))
            });
            Ok(found.into())
        });
        for (name, separator) in [("caseNamespace", "\\"), ("caseNamespacePath", "/")] {
            filters.add(name, &["value"], move |_, arguments| Ok(namespace(&arguments.text(0)?, separator).into()));
        }
        filters.add("escapeJson", &["value"], |_, arguments| Ok(arguments.text(0)?.replace('\\', r"\\").into()));
        filters.add("enumExample", &["param"], move |_, arguments| {
            let member = |name: &str, key: &str| format!("{name}::{}()", constant(key));
            Ok(language.enum_example(arguments.subject(0)?, &member).into())
        });
    }
}

impl Writer for Php {
    fn string(&self, value: &str) -> String {
        quoted(value)
    }

    fn call(&self, method: &str, arguments: &str) -> String {
        format!("Query::{method}({arguments})")
    }
}

/// The name of a constant, which has no word boundaries.
fn constant(key: &str) -> String {
    key.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase()
}

fn namespace(namespace: &str, separator: &str) -> String {
    namespace.split('\\').map(case::pascal).collect::<Vec<_>>().join(separator)
}

fn indent(level: usize) -> String {
    "    ".repeat(level)
}

/// An example of an array, with a line for every item.
fn array_example(value: &Json, level: usize) -> String {
    let item = |value: &Json| match value {
        Json::Array(_) | Json::Object(_) => array_example(value, level + 1),
        Json::String(value) => quoted(value),
        _ => literal(value),
    };
    let items: Vec<String> = match value {
        Json::Object(members) => {
            members.iter().map(|(name, member)| format!("{} => {}", quoted(name), item(member))).collect()
        }
        _ => value::array_values(value).map(item).collect(),
    };
    if items.is_empty() {
        return "[]".to_owned();
    }
    let inner = indent(level + 2);
    format!("[\n{inner}{}\n{}]", items.join(&format!(",\n{inner}")), indent(level + 1))
}

/// A value on one line, with arrays in the short syntax that Pint requires.
fn literal(value: &Json) -> String {
    match value {
        Json::Array(items) => format!("[{}]", items.iter().map(literal).collect::<Vec<_>>().join(", ")),
        Json::Bool(value) => value.to_string(),
        Json::Null => "null".to_owned(),
        Json::Number(_) => value::to_string(value).unwrap_or_default(),
        Json::Object(members) => {
            let members: Vec<String> =
                members.iter().map(|(name, member)| format!("{} => {}", string(name), literal(member))).collect();
            format!("[{}]", members.join(", "))
        }
        Json::String(value) => string(value),
    }
}

fn string(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', r"\\").replace('"', "\\\"").replace('$', r"\$"))
}

/// A response with the properties a model requires, for the tests of the SDK.
fn model_payload(name: &str, api: &Api, level: usize) -> String {
    let specification: &Specification = &api.specification;
    let Some(object) = object(specification, name) else { return "[]".to_owned() };
    let inner = indent(level);
    let lines: Vec<String> = object
        .properties
        .iter()
        .filter(|(name, _)| object.required.contains(*name))
        .map(|(name, property)| {
            format!("{inner}{} => {}", string(name), property_payload(name, property, api, level + 1))
        })
        .collect();
    if lines.is_empty() {
        return "[]".to_owned();
    }
    format!("[\n{}\n{}]", lines.join(",\n"), indent(level.saturating_sub(1)))
}

fn property_payload(name: &str, property: &Shared<Schema>, api: &Api, level: usize) -> String {
    let subject = Subject::from(property);
    let is_list = subject.items().is_some();
    if let Some(model) = subject.model() {
        if !is_list {
            return model_payload(&model, api, level);
        }
        let payload = model_payload(&model, api, level + 1);
        return format!("[\n{}{payload}\n{}]", indent(level), indent(level.saturating_sub(1)));
    }
    if api.uses_enum_type(subject) {
        let first = subject.enum_schema().values.first().and_then(value::to_string).unwrap_or_default();
        return if is_list { format!("[{}]", string(&first)) } else { string(&first) };
    }

    let example = subject.example();
    match subject.schema_type() {
        SchemaType::Array | SchemaType::Object => "[]".to_owned(),
        SchemaType::Boolean => "true".to_owned(),
        SchemaType::Integer if example.is_null() => "1".to_owned(),
        SchemaType::Number if example.is_null() => "1.0".to_owned(),
        SchemaType::File | SchemaType::Integer | SchemaType::Number => literal(&example),
        SchemaType::String if subject::has_example(&example) => string(&value::to_string(&example).unwrap_or_default()),
        SchemaType::String => string(&format!("[{}]", case::upper(name))),
    }
}
