mod files;
mod literal;

use php_std::{
    json::{self, Flags},
    value,
};
use serde_json::Value as Json;
use twig_rs::runtime::Params;
use utopia_openapi::model::{Kind, Operation, Schema, Shared};

use super::Language;
use crate::{
    Api, Arguments, Endpoint, File, Filters, MethodType, Node, Result, SchemaType, Subject,
    api::{is_generic, response_models},
    case,
    filters::{WHITESPACE, wrap},
    node, pattern, permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "class",
    "deinit",
    "enum",
    "extension",
    "func",
    "import",
    "init",
    "internal",
    "let",
    "operator",
    "private",
    "protocol",
    "public",
    "static",
    "struct",
    "subscript",
    "typealias",
    "var",
    "break",
    "case",
    "continue",
    "default",
    "do",
    "else",
    "fallthrough",
    "for",
    "if",
    "in",
    "return",
    "switch",
    "where",
    "while",
    "repeat",
    "as",
    "dynamicType",
    "false",
    "is",
    "nil",
    "self",
    "super",
    "true",
    "associativity",
    "convenience",
    "dynamic",
    "didSet",
    "final",
    "get",
    "infix",
    "inout",
    "lazy",
    "left",
    "mutating",
    "none",
    "nonmutating",
    "optional",
    "override",
    "postfix",
    "precedence",
    "prefix",
    "required",
    "right",
    "set",
    "unowned",
    "weak",
    "willSet",
    "Type",
];

const OVERRIDES: &[(&str, &str)] = &[("enum", "xenum")];

/// An SDK in Swift.
#[derive(Debug, Clone, Copy)]
pub struct Swift {
    name: &'static str,
    files: fn() -> Vec<File>,
    /// Whether the SDK opens the browser itself to sign in, and then answers
    /// with whether that succeeded.
    opens_browser: bool,
}

impl Swift {
    /// The SDK for servers.
    pub const SWIFT: Self = Self { name: "Swift", files: files::swift, opens_browser: false };

    /// The SDK for Apple platforms.
    pub const APPLE: Self = Self { name: "Apple", files: files::apple, opens_browser: true };

    /// The type of a value. The models have a module of their own, in which a
    /// property names them without it.
    fn type_of(self, subject: Subject<'_>, api: &Api, is_property: bool) -> String {
        let module = &api.specification.info.title;
        let listed = |name: String| if subject.items().is_some() { format!("[{name}]") } else { name };
        if api.uses_enum_type(subject) {
            let name = api.enum_name(subject);
            let name = if name.is_empty() { subject.name().unwrap_or_default() } else { &name };
            return listed(format!("{module}Enums.{}", case::pascal(name)));
        }
        if let Some(model) = subject.model() {
            let name = case::pascal(&model);
            return listed(if is_property { name } else { format!("{module}Models.{name}") });
        }

        match subject.schema_type() {
            SchemaType::Integer => "Int".to_owned(),
            SchemaType::Number => "Double".to_owned(),
            SchemaType::String => "String".to_owned(),
            SchemaType::File => "InputFile".to_owned(),
            SchemaType::Boolean => "Bool".to_owned(),
            SchemaType::Array if subject.is_nested_parameter() => "[[AnyCodable]]".to_owned(),
            // A union or any value has no type that is `Codable`.
            SchemaType::Array => match subject.items() {
                Some(items) if subject.has_typed_items() && !is_untyped(items.into()) => {
                    format!("[{}]", self.type_of(items.into(), api, false))
                }
                _ => "[AnyCodable]".to_owned(),
            },
            SchemaType::Object if is_property => "[String: AnyCodable]".to_owned(),
            SchemaType::Object => "Any".to_owned(),
        }
    }

    fn return_type(self, operation: &Operation, generic: &str, api: &Api) -> String {
        let specification = &api.specification;
        match api.method_type(operation) {
            Some(MethodType::WebAuth) if self.opens_browser => return "Bool".to_owned(),
            _ if operation.is_stream() => return "EventStream".to_owned(),
            Some(MethodType::WebAuth) => return "String?".to_owned(),
            Some(MethodType::Location) => return "ByteBuffer".to_owned(),
            _ if operation.is_text(specification) => return "String".to_owned(),
            _ => {}
        }

        match response_models(operation).as_slice() {
            [model] => {
                let name = format!("{}Models.{}", specification.info.title, case::pascal(model));
                with_generic(name, model, generic, api)
            }
            _ => "Any".to_owned(),
        }
    }

    /// The type of a property of a model, as written between the models.
    fn property_type(self, property: &Shared<Schema>, generic: &str, api: &Api) -> String {
        let kind = self.type_of(property.into(), api, true);
        match Subject::from(property).model() {
            Some(model) if is_generic(&api.specification, &model) => {
                let name = case::pascal(&model);
                kind.replace(&name, &format!("{name}<{generic}>"))
            }
            _ => kind,
        }
    }

    /// The code that turns a property of a model into a value of a dictionary.
    fn map_value(self, property: &Shared<Schema>, name: &str, required: bool, api: &Api) -> String {
        let name = escape(&self.identifier(name)).replace('$', "");
        let access = if required { "" } else { "?" };
        let subject = Subject::from(property);
        let member = if subject.model().is_some() {
            "toMap()"
        } else if api.uses_enum_type(subject) {
            "rawValue"
        } else {
            return name;
        };
        if subject.items().is_some() {
            format!("{name}{access}.map {{ $0.{member} }}")
        } else {
            format!("{name}{access}.{member}")
        }
    }

    /// The members of an enumeration that an example uses.
    fn enum_members(self, subject: Subject<'_>) -> String {
        let members: Vec<String> =
            self.enum_examples(subject).iter().map(|key| format!(".{}", case::identifier(key))).collect();
        let list = members.join(", ");
        if subject.items().is_some() && !members.is_empty() { format!("[{list}]") } else { list }
    }
}

impl Language for Swift {
    fn name(&self) -> &'static str {
        self.name
    }

    fn files(&self) -> Vec<File> {
        (self.files)()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(self.type_of(subject, api, false))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]",
                SchemaType::Boolean => "false",
                SchemaType::File => "InputFile.fromPath(\"file.png\")",
                SchemaType::Integer | SchemaType::Number => "0",
                SchemaType::Object => "[:]",
                SchemaType::String if subject.omits_example() => "nil",
                SchemaType::String => "\"\"",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::File | SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    format!("[{}]", permission::calls(&permissions, "", ".", '"', str::to_owned))
                } else if let Some(queries) = query::parse(&text) {
                    self.list(&queries, "    ")
                } else {
                    match decode(&text) {
                        Some(list @ Json::Array(_)) => literal::value(&list, 0),
                        _ => text,
                    }
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::String => format!("\"{text}\""),
            SchemaType::Object => match decode(&text) {
                Some(object @ Json::Object(_)) => literal::value(&object, 0),
                _ => "[:]".to_owned(),
            },
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn overrides(&self) -> &'static [(&'static str, &'static str)] {
        OVERRIDES
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn property_identifier(&self, name: &str) -> Option<String> {
        Some(self.identifier(name).replace('$', ""))
    }

    fn add_filters(&self, filters: &mut Filters) {
        add_types(filters, *self);
        add_text(filters);
    }
}

impl Writer for Swift {
    fn string(&self, value: &str) -> String {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }

    fn argument(&self, name: &str, code: String) -> String {
        if matches!(name, "attribute" | "queries") { code } else { format!("{name}: {code}") }
    }
}

fn add_types(filters: &mut Filters, language: Swift) {
    let parameters = Params::new().req("method").req("spec").opt("generic", "T");
    filters.insert("returnType", parameters, false, move |api, arguments| {
        Ok(language.return_type(arguments.operation(0)?, &arguments.text(2)?, api).into())
    });
    let parameters = Params::new().req("property").req("spec").opt("generic", "T: Codable");
    filters.insert("modelType", parameters, false, |api, arguments| {
        let model = api.schema_name(schema(arguments)?);
        Ok(with_generic(case::pascal(&model), &model, &arguments.text(2)?, api).into())
    });
    let parameters = Params::new().req("property").req("spec").opt("generic", "T");
    filters.insert("propertyType", parameters, false, move |api, arguments| {
        Ok(language.property_type(schema(arguments)?, &arguments.text(2)?, api).into())
    });
    filters.add("isAnyCodableArray", &["property", "spec"], |_, arguments| {
        let property = arguments.subject(0)?;
        let is_object = |items| Subject::from(items).schema_type() == SchemaType::Object;
        Ok((property.items().is_some_and(is_object) && property.model().is_none()).into())
    });
    filters
        .add("isAnyCodableObject", &["property", "spec"], |_, arguments| Ok(is_untyped(arguments.subject(0)?).into()));
    filters.add("hasGenericType", &["model", "spec"], |api, arguments| {
        Ok(is_generic(&api.specification, &arguments.text(0)?).into())
    });
    filters.add("enumExample", &["param"], move |_, arguments| Ok(language.enum_members(arguments.subject(0)?).into()));
    filters.add_safe("modelToMapValue", &["property", "name", "required"], move |api, arguments| {
        Ok(language.map_value(schema(arguments)?, &arguments.text(1)?, arguments.boolean(2), api).into())
    });
    filters.add_safe("swiftErasedDefault", &["property"], move |_, arguments| {
        let property = schema(arguments)?;
        let default = language.model_default(property.into(), true);
        Ok(erased_default(property, node::to_json(&node::json(&default))).into())
    });
}

fn add_text(filters: &mut Filters) {
    filters.add("escapeSwiftKeyword", &["value"], |_, arguments| Ok(escape(&arguments.text(0)?).into()));
    filters.add("caseEnumKey", &["value"], |_, arguments| {
        let key = arguments.text(0)?;
        let replacement = OVERRIDES.iter().find(|(name, _)| *name == key).map(|(_, replacement)| *replacement);
        Ok(case::identifier(replacement.unwrap_or(&key)).into())
    });
    filters.add_safe("swiftLiteral", &["value"], |_, arguments| {
        Ok(literal::value(&without_keys(node::to_json(arguments.value(0))), 0).into())
    });
    let parameters = Params::new().req("value").opt("width", 75).opt("prefix", "    ///");
    filters.insert("swiftDoc", parameters, true, |_, arguments| {
        let width = usize::try_from(arguments.integer(1)).unwrap_or_default();
        Ok(documentation(&arguments.text(0)?, width, &arguments.text(2)?).into())
    });
    filters.insert("swiftIndent", Params::new().req("value").opt("spaces", 4), true, |_, arguments| {
        let spaces = usize::try_from(arguments.integer(1)).unwrap_or_default();
        Ok(pattern::replace("/^(?=.)/m", &" ".repeat(spaces), &arguments.text(0)?).into())
    });
}

fn schema(arguments: &Arguments) -> Result<&Shared<Schema>> {
    match arguments.node(0)? {
        Node::Schema(schema) => Ok(schema),
        _ => Err(arguments.invalid("a schema")),
    }
}

/// Whether it is an object that no model describes.
fn is_untyped(subject: Subject<'_>) -> bool {
    subject.schema_type() == SchemaType::Object && subject.model().is_none()
}

fn with_generic(name: String, model: &str, generic: &str, api: &Api) -> String {
    if is_generic(&api.specification, model) { format!("{name}<{generic}>") } else { name }
}

fn escape(name: &str) -> String {
    if KEYWORDS.contains(&name) { format!("`{name}`") } else { name.to_owned() }
}

/// The default of a property as a value of a dictionary of any values.
fn erased_default(property: &Shared<Schema>, default: Json) -> String {
    let is_list = Subject::from(property).items().is_some();
    match default {
        Json::Array(items) if items.is_empty() && !is_list => "[String: Any]()".to_owned(),
        Json::Object(members) if is_list => literal::erased(&members.into_values().collect()),
        Json::Number(number) if number.is_i64() && matches!(property.kind, Kind::Number(_)) => format!("{number}.0"),
        default => literal::erased(&default),
    }
}

/// A value with every object as the list of its members, which is how the PHP
/// generator writes a default.
fn without_keys(value: Json) -> Json {
    match value {
        Json::Array(items) => items.into_iter().map(without_keys).collect(),
        Json::Object(members) => members.into_values().map(without_keys).collect(),
        value => value,
    }
}

/// A documentation comment, without spaces after the prefix of an empty line
/// or empty lines at the end.
fn documentation(value: &str, width: usize, prefix: &str) -> String {
    let wrapped: Vec<String> = value.split('\n').map(|line| wrap(line, width, "")).collect();
    let wrapped = wrapped.join("\n");
    let mut lines: Vec<String> =
        wrapped.split('\n').map(|line| format!("{prefix} {line}").trim_end_matches(WHITESPACE).to_owned()).collect();
    while lines.last().is_some_and(|line| line == prefix) {
        lines.pop();
    }
    lines.join("\n")
}

/// Reads JSON with `{}` apart from `[]`.
fn decode(example: &str) -> Option<Json> {
    let decoded = json::decode(example.as_bytes(), Some(false), 512, Flags::default()).ok()?;
    Some(decoded.to_json())
}
