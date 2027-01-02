mod files;
mod layout;
mod model;

use std::{any::Any, sync::Arc};

use php_std::{json::Flags, value};
use serde_json::Value as Json;
use twig_rs::{Object, Value, runtime::Params};
use utopia_openapi::model::{Operation, Schema, Shared};

use super::{Language, quoted};
use crate::{
    Api, Arguments, File, Filters, Node, Result, SchemaType, Subject, api, case,
    node::{self, json},
    pattern, permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "False", "class", "finally", "is", "return", "None", "continue", "for", "lambda", "try", "True", "def", "from",
    "nonlocal", "while", "and", "del", "global", "not", "with", "as", "elif", "if", "or", "yield", "assert", "else",
    "import", "pass", "break", "except", "in", "raise", "async",
];

const FILE: &str = "InputFile.from_path('file.png')";

/// An SDK in Python.
#[derive(Debug, Clone, Copy, Default)]
pub struct Python;

/// The default `{}` of a property, which the templates would otherwise see as
/// an empty list.
#[derive(Debug)]
struct EmptyObject;

impl Object for EmptyObject {
    fn type_name(&self) -> &str {
        "stdClass"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

impl Python {
    /// The type of a value, which is optional when it can be left out or null.
    fn type_of(self, subject: Subject<'_>, api: &Api) -> String {
        let name = self.required_type(subject, api);
        let optional = matches!(subject, Subject::Parameter(parameter) if !parameter.required);
        if optional || subject.schema().nullable { format!("Optional[{name}]") } else { name }
    }

    /// The type of a value that is always there.
    fn required_type(self, subject: Subject<'_>, api: &Api) -> String {
        let list = |name: String| if subject.items().is_some() { format!("List[{name}]") } else { name };
        if api.uses_enum_type(subject) {
            return list(case::pascal(&api.enum_type(subject)));
        }
        let models: Vec<String> = subject.models().iter().map(|model| case::pascal(model)).collect();
        if !models.is_empty() {
            return list(union(models));
        }
        match subject.schema_type() {
            SchemaType::Array if subject.is_nested_parameter() => "List[List[Any]]".to_owned(),
            SchemaType::Array => {
                format!("List[{}]", self.type_of(subject.items().unwrap_or_else(|| subject.schema()).into(), api))
            }
            SchemaType::Boolean => "bool".to_owned(),
            SchemaType::File => "InputFile".to_owned(),
            SchemaType::Integer | SchemaType::Number => "float".to_owned(),
            SchemaType::Object => "Dict[str, Any]".to_owned(),
            SchemaType::String => "str".to_owned(),
        }
    }

    /// The type of a property of a model. The items of a list have one only
    /// when the SDK builds them, since the published SDKs accept any others.
    fn property_type(self, subject: Subject<'_>, api: &Api) -> String {
        if subject.items().is_some() && subject.models().is_empty() && !api.uses_enum_type(subject) {
            return "List[Any]".to_owned();
        }
        self.required_type(subject, api)
    }

    /// The name of a property in a model, with a number when another property
    /// before it has the same one.
    fn field_name<'a>(
        self,
        property: &Shared<Schema>,
        properties: impl IntoIterator<Item = (String, &'a Shared<Schema>)>,
    ) -> String {
        let mut names = Vec::new();
        for (name, candidate) in properties {
            let name = case::underscored(name.trim_start_matches('$'));
            names.push(self.escape_keyword(if name.is_empty() { "value" } else { &name }));
            if Shared::ptr_eq(candidate, property) {
                break;
            }
        }
        let name = names.pop().unwrap_or_default();
        match names.iter().filter(|other| **other == name).count() {
            0 => name,
            count => format!("{name}_{}", count + 1),
        }
    }
}

impl Language for Python {
    fn name(&self) -> &'static str {
        "Python"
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
                SchemaType::Array => "[]",
                SchemaType::Boolean | SchemaType::Integer | SchemaType::Number => "None",
                SchemaType::File => FILE,
                SchemaType::Object => "{}",
                SchemaType::String if subject.omits_example() => "None",
                SchemaType::String => "''",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    format!("[{}]", permission::calls(&permissions, "", ".", '"', str::to_owned))
                } else if let Some(queries) = query::parse(&text) {
                    self.list(&queries, "    ")
                } else {
                    text
                }
            }
            SchemaType::Boolean => boolean(value::truthy(&example)).to_owned(),
            SchemaType::File | SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object if text == "{}" => text,
            SchemaType::Object => object_example(text),
            SchemaType::String => format!("'{text}'"),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn add_filters(&self, filters: &mut Filters) {
        add_types(filters, *self);
        add_layouts(filters);
        add_examples(filters, *self);
    }
}

impl Writer for Python {
    fn string(&self, value: &str) -> String {
        quoted(value)
    }

    /// `and` and `or` are keywords, so their helpers have other names.
    fn call(&self, method: &str, arguments: &str) -> String {
        let name = case::lower(&pattern::replace("/(?<!^)[A-Z]/", "_$0", method));
        let suffix = if matches!(name.as_str(), "and" | "or") { "_queries" } else { "" };
        format!("Query.{name}{suffix}({arguments})")
    }

    fn boolean(&self, value: bool) -> String {
        boolean(value).to_owned()
    }
}

fn add_types(filters: &mut Filters, language: Python) {
    filters.add("hasGenericType", &["model", "spec"], |api, arguments| {
        Ok(api::is_generic(&api.specification, &arguments.text(0)?).into())
    });
    filters.add("hasGenericTypeProperty", &["properties", "spec"], |api, arguments| {
        let mut models = arguments.array(0)?.values().filter_map(|property| Node::of(property)?.subject()?.model());
        Ok(models.any(|model| api::is_generic(&api.specification, &model)).into())
    });
    filters.add("getServicePropertyType", &["value", "service", "spec"], move |api, arguments| {
        Ok(language.type_of(arguments.subject(0)?, api).into())
    });
    filters.add("getServiceEnumName", &["parameter", "service", "spec"], |api, arguments| {
        Ok(case::pascal(&api.enum_type(arguments.subject(0)?)).into())
    });
    filters.add("getModelPropertyType", &["value", "ownerName", "spec"], move |api, arguments| {
        Ok(language.property_type(arguments.subject(0)?, api).into())
    });
    filters.add("getModelFieldName", &["value", "properties"], move |_, arguments| {
        let properties = arguments.array(1)?.iter().filter_map(|(name, property)| match Node::of(property)? {
            Node::Schema(property) => Some((name.to_string(), property)),
            _ => None,
        });
        Ok(language.field_name(arguments.subject(0)?.schema(), properties).into())
    });
    filters.insert("getResponseType", Params::new().req("method").opt("serviceName", ""), false, |_, arguments| {
        Ok(response_type(arguments.operation(0)?, &arguments.text(1)?).into())
    });
    filters.add("modelDefault", &["value"], move |api, arguments| {
        let subject = arguments.subject(0)?;
        let default = json(&language.model_default(subject, api.is_required(subject)));
        Ok(match &default {
            Value::Array(items) if items.is_empty() && subject.items().is_none() => {
                Value::Object(Arc::new(EmptyObject))
            }
            _ => default,
        })
    });
}

fn add_layouts(filters: &mut Filters) {
    filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::constant(&arguments.text(0)?).into()));
    filters.add("formatDocstring", &["description", "indent"], |_, arguments| {
        Ok(layout::docstring(&arguments.text(0)?, level(arguments, 1)).into())
    });
    filters.add("formatModelFieldType", &["type"], |_, arguments| Ok(layout::field_type(&arguments.text(0)?).into()));
    filters.add("formatCall", &["statement"], |_, arguments| Ok(layout::call(&arguments.text(0)?).into()));
    filters.add("formatCondition", &["clauses", "indent"], |_, arguments| {
        Ok(layout::condition(&arguments.texts(0)?, level(arguments, 1)).into())
    });
    filters.add("formatParamValue", &["paramName", "paramType", "isMultipartFormData"], |_, arguments| {
        let name = arguments.text(0)?;
        Ok(if arguments.boolean(2) && arguments.text(1)? == SchemaType::Boolean.as_str() {
            format!("str({name}).lower() if type({name}) is bool else {name}")
        } else {
            name
        }
        .into())
    });
    filters.add("pythonLiteral", &["value"], |_, arguments| {
        let value = arguments.value(0);
        Ok(match value {
            Value::Object(object) if object.as_any().is::<EmptyObject>() => "{}".to_owned(),
            _ => literal(&node::to_json(value)),
        }
        .into())
    });
}

fn add_examples(filters: &mut Filters, language: Python) {
    filters.add("enumExample", &["param"], move |_, arguments| {
        let member = |name: &str, key: &str| format!("{name}.{}", case::constant(key));
        Ok(language.enum_example(arguments.subject(0)?, &member).into())
    });
    filters.insert(
        "requestModelExample",
        Params::new().req("parameter").req("spec").opt("serviceName", ""),
        false,
        move |api, arguments| {
            let subject = arguments.subject(0)?;
            let service = arguments.text(2)?;
            Ok(match subject.model() {
                Some(model) => {
                    let example = language.instance_example(&model, &api.specification, &service);
                    if subject.items().is_some() { format!("[{example}]") } else { example }
                }
                None => language.example(subject),
            }
            .into())
        },
    );
    filters.add("responseModelExample", &["model", "spec"], |api, arguments| {
        let response = model::response(&arguments.text(0)?, &api.specification, &mut Vec::new());
        Ok(model::literal(&response, 8).into())
    });
    filters.add("additionalPropertiesExpectations", &["model", "spec", "target"], |api, arguments| {
        let [model, target] = [arguments.text(0)?, arguments.text(2)?];
        let lines = model::expectations(&model, &api.specification, &target, &mut Vec::new());
        let lines: Vec<String> = lines.iter().map(|line| format!("        {line}")).collect();
        Ok(lines.join("\n").into())
    });
}

fn level(arguments: &Arguments, index: usize) -> usize {
    usize::try_from(arguments.integer(index)).unwrap_or_default()
}

fn boolean(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}

fn union(mut names: Vec<String>) -> String {
    if names.len() == 1 { names.remove(0) } else { format!("Union[{}]", names.join(", ")) }
}

/// What a method returns, as its docstring says it.
fn response_type(operation: &Operation, service: &str) -> String {
    let models = api::response_models(operation);
    let names: Vec<String> =
        models.iter().filter(|model| !model.is_empty()).map(|model| model_name(model, service)).collect();
    if names.is_empty() { "Any".to_owned() } else { union(names) }
}

/// The name a service imports a model as, which differs from its own.
fn model_name(model: &str, service: &str) -> String {
    let name = case::pascal(model);
    if !service.is_empty() && name == case::pascal(service) { format!("{name}Model") } else { name }
}

/// The example is JSON, with `True` and `False` for booleans. The published
/// examples keep `null` and change the words in strings too.
fn object_example(text: String) -> String {
    let formatted = subject::encode(&subject::decode(&text), Flags::PRETTY_PRINT | Flags::UNESCAPED_SLASHES);
    if matches!(formatted.as_str(), "" | "0") {
        return text;
    }
    formatted.replace("true", "True").replace("false", "False").replace('\n', "\n    ")
}

/// A value on one line.
fn literal(value: &Json) -> String {
    match value {
        Json::Array(items) => format!("[{}]", items.iter().map(literal).collect::<Vec<_>>().join(", ")),
        Json::Bool(value) => boolean(*value).to_owned(),
        Json::Null => "None".to_owned(),
        Json::Number(_) => subject::encode(value, Flags::PRESERVE_ZERO_FRACTION),
        Json::Object(members) => {
            let members: Vec<String> =
                members.iter().map(|(name, member)| format!("{}: {}", string(name), literal(member))).collect();
            format!("{{{}}}", members.join(", "))
        }
        Json::String(value) => string(value),
    }
}

/// A string in the escapes of JSON, which Python shares, in single quotes.
fn string(value: &str) -> String {
    let encoded = subject::encode(&Json::from(value), Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE);
    let content = encoded.strip_prefix('"').and_then(|content| content.strip_suffix('"')).unwrap_or_default();
    format!("'{}'", content.replace("\\\"", "\"").replace('\'', "\\'"))
}
