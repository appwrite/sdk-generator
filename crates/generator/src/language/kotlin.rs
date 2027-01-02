mod files;
mod syntax;

use serde_json::Value as Json;
use twig_rs::runtime::Params;
use utopia_openapi::{
    Specification,
    model::{AdditionalProperties, Kind, Operation, Schema, Shared},
};

use self::syntax::Syntax;
use super::Language;
use crate::{
    Api, Arguments, Endpoint, File, Filters, MethodType, Node, Result, SchemaType, Subject,
    api::{is_generic, response_models},
    case, node, pattern,
    query::Writer,
};

const KEYWORDS: &[&str] = &[
    "abstract",
    "actual",
    "annotation",
    "as",
    "assert",
    "break",
    "case",
    "catch",
    "class",
    "companion",
    "const",
    "constructor",
    "continue",
    "crossinline",
    "delegate",
    "do",
    "dynamic",
    "else",
    "enum",
    "expect",
    "field",
    "final",
    "finally",
    "for",
    "fun",
    "if",
    "import",
    "in",
    "inner",
    "infix",
    "init",
    "inline",
    "interface",
    "internal",
    "is",
    "it",
    "lateinit",
    "noinine",
    "object",
    "open",
    "operator",
    "out",
    "override",
    "package",
    "protected",
    "private",
    "public",
    "reified",
    "return",
    "sealed",
    "suspend",
    "super",
    "switch",
    "synchronized",
    "tailrec",
    "this",
    "throw",
    "transient",
    "try",
    "typealias",
    "vararg",
    "when",
    "where",
    "while",
    "path",
];

/// An SDK in Kotlin, with examples in Kotlin and Java.
#[derive(Debug, Clone, Copy)]
pub struct Kotlin {
    name: &'static str,
    files: fn() -> Vec<File>,
}

impl Kotlin {
    /// The SDK for servers.
    pub const SERVER: Self = Self { name: "Kotlin", files: files::server };

    /// The SDK for Android.
    pub const ANDROID: Self = Self { name: "Android", files: files::android };

    /// The members of an enumeration that an example uses.
    fn enum_members(self, subject: Subject<'_>, syntax: Syntax) -> String {
        let name = case::pascal(subject.enum_title());
        let members: Vec<String> =
            self.enum_examples(subject).iter().map(|key| format!("{name}.{}", case::constant(key))).collect();
        let list = members.join(", ");
        if subject.items().is_some() && !members.is_empty() { syntax.values(&list) } else { list }
    }
}

impl Language for Kotlin {
    fn name(&self) -> &'static str {
        self.name
    }

    fn files(&self) -> Vec<File> {
        (self.files)()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(type_of(subject, &api.enum_type(subject)))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        Syntax::Kotlin.example(subject)
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn property_identifier(&self, name: &str) -> Option<String> {
        Some(self.escape_keyword(&self.identifier(name)).replace('$', ""))
    }

    fn add_filters(&self, filters: &mut Filters) {
        add_types(filters);
        add_examples(filters, *self);
    }
}

fn add_types(filters: &mut Filters) {
    let parameters = Params::new().req("method").req("spec").req("namespace").opt("generic", "T");
    filters.insert("returnType", parameters, false, |api, arguments| {
        Ok(return_type(arguments.operation(0)?, api, &arguments.text(2)?, &arguments.text(3)?).into())
    });
    let parameters = Params::new().req("property").req("spec").opt("generic", "T");
    filters.insert("modelType", parameters.clone(), false, |api, arguments| {
        Ok(model_type(&api.schema_name(schema(arguments)?), &arguments.text(2)?, api).into())
    });
    filters.insert("propertyType", parameters, false, |api, arguments| {
        Ok(property_type(arguments.subject(0)?, &arguments.text(2)?, api).into())
    });
    filters.add("hasGenericType", &["model", "spec"], |api, arguments| {
        Ok(is_generic(&api.specification, &arguments.text(0)?).into())
    });
    filters.add("propertyAssignment", &["property", "spec"], |api, arguments| {
        Ok(assignment(schema(arguments)?, api).into())
    });
}

fn add_examples(filters: &mut Filters, language: Kotlin) {
    filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::constant(&arguments.text(0)?).into()));
    filters.add_safe("kotlinDoc", &["value"], |_, arguments| {
        Ok(pattern::replace(r"/[ \t]+$/m", "", &arguments.text(0)?).into())
    });
    filters.add_safe("javaParamExample", &["param"], |_, arguments| {
        Ok(Syntax::Java.example(arguments.subject(0)?).into())
    });
    filters.insert("enumExample", Params::new().req("param").opt("lang", "kotlin"), false, move |_, arguments| {
        let syntax = if arguments.text(1)? == "java" { Syntax::Java } else { Syntax::Kotlin };
        Ok(language.enum_members(arguments.subject(0)?, syntax).into())
    });
    filters.add("javaEnumExample", &["param"], move |_, arguments| {
        Ok(language.enum_members(arguments.subject(0)?, Syntax::Java).into())
    });
}

fn schema(arguments: &Arguments) -> Result<&Shared<Schema>> {
    match arguments.node(0)? {
        Node::Schema(schema) => Ok(schema),
        _ => Err(arguments.invalid("a schema")),
    }
}

/// The type of a value, with the name of its enumeration. An enumeration in a
/// list of lists has only the name it declares itself.
fn type_of(subject: Subject<'_>, enumeration: &str) -> String {
    let class = if subject.is_string_enum() && !subject.is_open_string_enum() {
        Some(format!("io.appwrite.enums.{}", case::pascal(enumeration)))
    } else {
        subject.model().map(|model| format!("io.appwrite.models.{}", case::pascal(&model)))
    };
    if let Some(class) = class {
        return if subject.items().is_some() { format!("List<{class}>") } else { class };
    }

    match subject.schema_type() {
        SchemaType::Array if subject.is_nested_parameter() => "List<List<Any>>".to_owned(),
        SchemaType::Array => {
            let items = Subject::from(subject.items().unwrap_or_else(|| subject.schema()));
            format!("List<{}>", type_of(items, items.enum_title()))
        }
        SchemaType::Boolean => "Boolean".to_owned(),
        SchemaType::File => "InputFile".to_owned(),
        SchemaType::Integer => "Long".to_owned(),
        SchemaType::Number => "Double".to_owned(),
        SchemaType::Object => "Map<String, Any?>".to_owned(),
        SchemaType::String => "String".to_owned(),
    }
}

fn model_type(model: &str, generic: &str, api: &Api) -> String {
    let name = case::pascal(model);
    if is_generic(&api.specification, model) { format!("{name}<{generic}>") } else { name }
}

fn return_type(operation: &Operation, api: &Api, namespace: &str, generic: &str) -> String {
    if operation.is_stream() {
        return format!("kotlinx.coroutines.flow.Flow<{namespace}.models.StreamEvent>");
    }
    let kind = api.method_type(operation);
    if kind == Some(MethodType::WebAuth) || operation.is_text(&api.specification) {
        return "String".to_owned();
    }
    if kind == Some(MethodType::Location) {
        return "ByteArray".to_owned();
    }
    match response_models(operation).as_slice() {
        [model] => format!("{namespace}.models.{}", model_type(model, generic, api)),
        _ => "Any".to_owned(),
    }
}

/// The type of a property of a model. The file of the model imports the
/// enumerations, so only one in a list has its full name.
fn property_type(property: Subject<'_>, generic: &str, api: &Api) -> String {
    let kind = type_of(property, &api.enum_type(property));
    let kind = match property.model() {
        Some(model) => {
            kind.replace(&format!("io.appwrite.models.{}", case::pascal(&model)), &model_type(&model, generic, api))
        }
        None => kind,
    };
    let kind = if kind.starts_with("List<") { kind } else { kind.replace("io.appwrite.enums.", "") };
    if api.is_required(property) { kind } else { format!("{kind}?") }
}

/// The code that reads a property of a model from a map.
fn assignment(schema: &Shared<Schema>, api: &Api) -> String {
    let property = Subject::from(schema);
    let name = api.schema_name(schema);
    let required = api.is_required(property);
    let (cast, access) = if required { ("as", ".") } else { ("as?", "?.") };

    let mut value = format!("map[\"{}\"]", name.replace('$', r"\$"));
    let default = node::to_json(&node::json(&api.language.model_default(property, required)));
    if !default.is_null() {
        let key = Syntax::Kotlin.string_literal(&name);
        let default = literal(&default, Some(schema), &api.specification);
        value = format!("(if (map.containsKey({key})) {value} else {default})");
    }

    let is_list = property.items().is_some();
    if let Some(model) = property.model() {
        let class = case::pascal(&model);
        let nested = if is_generic(&api.specification, &model) { ", nestedType" } else { "" };
        return if is_list {
            format!("({value} {cast} List<Map<String, Any>>){access}map {{ {class}.from(map = it{nested}) }}")
        } else if required {
            format!("{class}.from(map = {value} as Map<String, Any>{nested})")
        } else {
            format!("({value} as? Map<String, Any>)?.let {{ {class}.from(map = it{nested}) }}")
        };
    }
    if api.uses_enum_type(property) {
        let class = case::pascal(&api.enum_type(property));
        // The elements of a list this SDK does not know yet are skipped, so
        // that the rest of the model can still be read.
        return if is_list {
            format!(
                "({value} {cast} List<*>){access}mapNotNull {{ value -> io.appwrite.enums.{class}.values().find {{ it.value == value }} }}"
            )
        } else if required {
            format!("{class}.values().find {{ it.value == {value} as String }}!!")
        } else {
            format!("{class}.values().find {{ it.value == ({value} as? String) }}")
        };
    }

    match property.schema_type() {
        SchemaType::Integer => format!("({value} {cast} Number){access}toLong()"),
        SchemaType::Number => format!("({value} {cast} Number){access}toDouble()"),
        _ => format!("{value} {cast} {}", type_of(property, "")),
    }
}

/// A default written in Kotlin, with every number in the type that its schema
/// gives it.
fn literal(value: &Json, schema: Option<&Shared<Schema>>, specification: &Specification) -> String {
    let items: Vec<(String, &Json)> = match value {
        Json::Null | Json::Bool(_) => return value.to_string(),
        Json::Number(number) => {
            let kind = match schema.map(|schema| Subject::from(schema).schema_type()) {
                Some(kind @ (SchemaType::Integer | SchemaType::Number)) => kind,
                _ if number.is_f64() => SchemaType::Number,
                _ => SchemaType::Integer,
            };
            return Syntax::Kotlin.number(&php_std::value::to_string(value).unwrap_or_default(), kind);
        }
        Json::String(value) => return Syntax::Kotlin.string_literal(value),
        Json::Array(_) | Json::Object(_) => syntax::entries(value),
    };

    let model =
        schema.filter(|schema| !matches!(schema.kind, Kind::Array(_))).and_then(|schema| Subject::from(schema).model());
    let schema = match model {
        Some(model) => specification.schemas.get(&model),
        None => schema,
    };
    let (object, list) = match schema.map(|schema| &schema.kind) {
        Some(Kind::Object(object)) => (Some(object), None),
        Some(Kind::Array(array)) => (None, Some(&array.items)),
        _ => (None, None),
    };
    if list.is_some() || (object.is_none() && value.is_array()) {
        let items: Vec<String> = items.iter().map(|(_, item)| literal(item, list, specification)).collect();
        return format!("listOf<Any?>({})", items.join(", "));
    }

    let pairs: Vec<String> = items
        .iter()
        .map(|(name, item)| {
            let schema = object.and_then(|object| {
                object.properties.get(name).or(match &object.additional_properties {
                    Some(AdditionalProperties::Schema(schema)) => Some(schema),
                    _ => None,
                })
            });
            format!("{} to {}", Syntax::Kotlin.string_literal(name), literal(item, schema, specification))
        })
        .collect();
    format!("mapOf<String, Any?>({})", pairs.join(", "))
}
