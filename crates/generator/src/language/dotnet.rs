mod files;
mod flags;
mod literal;
mod meta;

use std::path::Path;

use php_std::{string, value};
use twig_rs::{Value, runtime::Params};

use super::Language;
use crate::{
    Api, File, Filters, Result, SchemaType, Settings, Subject, case, permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "abstract",
    "add",
    "alias",
    "as",
    "ascending",
    "async",
    "await",
    "base",
    "bool",
    "break",
    "by",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "continue",
    "decimal",
    "default",
    "delegate",
    "do",
    "double",
    "descending",
    "dynamic",
    "else",
    "enum",
    "equals",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "from",
    "get",
    "global",
    "goto",
    "group",
    "if",
    "implicit",
    "in",
    "int",
    "interface",
    "internal",
    "into",
    "is",
    "join",
    "let",
    "lock",
    "long",
    "nameof",
    "namespace",
    "new",
    "null",
    "object",
    "on",
    "operator",
    "orderby",
    "out",
    "override",
    "params",
    "partial",
    "private",
    "protected",
    "public",
    "readonly",
    "ref",
    "remove",
    "return",
    "sbyte",
    "sealed",
    "select",
    "set",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unmanaged",
    "unsafe",
    "ushort",
    "using",
    "using static",
    "value",
    "var",
    "virtual",
    "void",
    "volatile",
    "when",
    "where",
    "while",
    "yield",
    "path",
];

/// Types of the Unity engine.
const UNITY_TYPES: &[&str] =
    &["GameObject", "MonoBehaviour", "Transform", "Component", "ScriptableObject", "UnityEngine", "UnityEditor"];

/// Names of types that .NET or the SDK itself already has.
const OVERRIDES: &[(&str, &str)] = &[("Jwt", "JWT"), ("Domain", "XDomain")];

/// An SDK in C#.
#[derive(Debug, Clone, Copy)]
pub struct DotNet {
    name: &'static str,
    files: fn() -> Vec<File>,
    /// Names that are reserved besides the keywords.
    types: &'static [&'static str],
    streams: bool,
    /// Whether every file needs a `.meta` next to it.
    meta: bool,
}

impl DotNet {
    /// The SDK for servers.
    pub const SERVER: Self = Self { name: "DotNet", files: files::server, types: &[], streams: true, meta: false };

    /// The package for Unity. A request in Unity hands over its response once
    /// it is complete, so the events of a stream cannot be read yet.
    pub const UNITY: Self = Self { name: "Unity", files: files::unity, types: UNITY_TYPES, streams: false, meta: true };

    /// The package for Unity in a project that runs its tests. Unity writes the
    /// `.meta` files of a project itself.
    pub const UNITY_PROJECT: Self = Self { files: files::unity_project, meta: false, ..Self::UNITY };

    /// The name of a property of a model.
    fn property_name(self, model: &str, property: &str) -> String {
        let name = case::pascal(&property.replace('$', ""));
        // A model has a static method `From`, and a member cannot have the
        // name of its type.
        let name = if name == type_identifier(model) || name == "From" { format!("X{name}") } else { name };
        self.escape_keyword(&name)
    }

    /// The member of an enumeration that an example uses, or a list of them.
    fn enum_members(self, subject: Subject<'_>) -> String {
        let name = case::pascal(subject.enum_title());
        let members: Vec<String> =
            self.enum_examples(subject).iter().map(|key| format!("{name}.{}", case::pascal(key))).collect();
        let list = members.join(", ");
        if subject.items().is_some() && !members.is_empty() { format!("new List<{name}> {{ {list} }}") } else { list }
    }
}

impl Language for DotNet {
    fn name(&self) -> &'static str {
        self.name
    }

    fn files(&self) -> Vec<File> {
        (self.files)()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(type_of(subject, Some(api)))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => {
                    format!("new List<{}>()", type_of(subject.items().unwrap_or_else(|| subject.schema()).into(), None))
                }
                SchemaType::Boolean => "false".to_owned(),
                SchemaType::File => "InputFile.FromPath(\"./path-to-files/image.jpg\")".to_owned(),
                SchemaType::Integer | SchemaType::Number => "0".to_owned(),
                SchemaType::Object => "[object]".to_owned(),
                SchemaType::String if subject.omits_example() => "null".to_owned(),
                SchemaType::String => "\"\"".to_owned(),
            };
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    let calls = permission::calls(&permissions, "", ".", '"', case::upper_first);
                    format!("new List<string> {{ {calls} }}")
                } else if let Some(queries) = query::parse(&text) {
                    Queries.list(&queries, "    ")
                } else {
                    literal::objects(&text).unwrap_or(text)
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File | SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object if text == "{}" => "[object]".to_owned(),
            SchemaType::Object => format!("new {}", literal::anonymous(&text).unwrap_or(text)),
            SchemaType::String => format!("\"{text}\""),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn overrides(&self) -> &'static [(&'static str, &'static str)] {
        OVERRIDES
    }

    fn supports_streams(&self) -> bool {
        self.streams
    }

    fn escape_keyword(&self, name: &str) -> String {
        if KEYWORDS.contains(&name) || self.types.contains(&name) { format!("@{name}") } else { name.to_owned() }
    }

    fn finish(&self, target: &Path, _settings: &Settings) -> Result<()> {
        if self.meta { meta::write(target, "") } else { Ok(()) }
    }

    fn add_filters(&self, filters: &mut Filters) {
        let language = *self;
        flags::add(filters);
        filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::pascal(&arguments.text(0)?).into()));
        filters.add("overrideProperty", &["property", "class"], |_, arguments| {
            Ok(match (arguments.text(1)?.as_str(), arguments.text(0)?) {
                ("provider", property) if property == "Provider" => "MessagingProvider".into(),
                (_, property) => property.into(),
            })
        });
        filters.insert(
            "propertyType",
            Params::new().req("property").opt("spec", Value::Null),
            false,
            |api, arguments| Ok(property_type(arguments.subject(0)?, api).into()),
        );
        filters.add_safe("csharpDefault", &["property"], move |_, arguments| {
            let property = arguments.subject(0)?;
            let default = language.model_default(property, true);
            Ok(literal::default(&default, property.schema_type() == SchemaType::Object).into())
        });
        filters.add_safe("toMapValue", &["property", "resolvedName", "spec"], |api, arguments| {
            Ok(map_value(arguments.subject(0)?, &arguments.text(1)?, api).into())
        });
        filters.add("enumExample", &["param"], move |_, arguments| {
            Ok(language.enum_members(arguments.subject(0)?).into())
        });

        filters.add_function("sub_schema", &["property", "required", "spec"], true, |api, arguments| {
            let optional = if arguments.boolean(1) { "" } else { "?" };
            Ok(format!("{}{optional}", property_type(arguments.subject(0)?, api)).into())
        });
        filters.add_function("property_name", &["definition", "property"], false, move |_, arguments| {
            Ok(language.property_name(&arguments.text(0)?, &arguments.text(1)?).into())
        });
    }
}

/// How the examples call the query helpers.
struct Queries;

impl Writer for Queries {
    fn string(&self, value: &str) -> String {
        format!("\"{}\"", String::from_utf8_lossy(&string::addcslashes(value.as_bytes(), b"\"\\")))
    }

    fn call(&self, method: &str, arguments: &str) -> String {
        format!("Query.{}({arguments})", case::upper_first(method))
    }

    fn values(&self, values: &str) -> String {
        format!("new List<object> {{ {values} }}")
    }

    fn delimiters(&self) -> (&'static str, &'static str) {
        ("new List<string> {", "}")
    }
}

/// The type of a value. Without the document, an enumeration is only known by
/// the name it has itself.
fn type_of(subject: Subject<'_>, api: Option<&Api>) -> String {
    let name = if subject.is_string_enum() && !subject.is_open_string_enum() {
        let name = match api {
            Some(api) => api.enum_name(subject),
            None => enum_title(subject).unwrap_or_default().to_owned(),
        };
        let name = if name.is_empty() { subject.name().unwrap_or_default() } else { &name };
        Some(format!("Appwrite.Enums.{}", case::pascal(name)))
    } else {
        subject.model().map(|model| format!("Appwrite.Models.{}", type_identifier(&model)))
    };
    if let Some(name) = name {
        return if subject.items().is_some() { format!("List<{name}>") } else { name };
    }

    match subject.schema_type() {
        SchemaType::Array if subject.is_nested_parameter() => "List<List<object>>".to_owned(),
        SchemaType::Array => {
            format!("List<{}>", type_of(subject.items().unwrap_or_else(|| subject.schema()).into(), api))
        }
        SchemaType::Boolean => "bool".to_owned(),
        SchemaType::File => "InputFile".to_owned(),
        SchemaType::Integer => "long".to_owned(),
        SchemaType::Number => "double".to_owned(),
        SchemaType::Object => "object".to_owned(),
        SchemaType::String => "string".to_owned(),
    }
}

/// The type of a property, as written between the models.
fn property_type(subject: Subject<'_>, api: &Api) -> String {
    let name = type_of(subject, Some(api));
    if subject.model().is_some() { name.replace("Appwrite.Models.", "") } else { name }
}

fn type_identifier(name: &str) -> String {
    let name = case::pascal(name);
    match OVERRIDES.iter().find(|(reserved, _)| *reserved == name) {
        Some((_, replacement)) => (*replacement).to_owned(),
        None => name,
    }
}

/// The name an enumeration has itself.
fn enum_title(subject: Subject<'_>) -> Option<&str> {
    subject.enum_string().and_then(|string| string.enum_name.as_deref()).or(subject.enum_schema().title.as_deref())
}

/// What a property called `name` is in the map that a request sends. A model
/// may be built without its constructor, so one it holds can always be null.
fn map_value(property: Subject<'_>, name: &str, api: &Api) -> String {
    let is_list = property.items().is_some();
    if property.model().is_some() {
        return if is_list { format!("{name}?.Select(it => it.ToMap()).ToList()") } else { format!("{name}?.ToMap()") };
    }
    if !api.uses_enum_type(property) {
        return name.to_owned();
    }
    let access = if api.is_required(property) { "." } else { "?." };
    if is_list { format!("{name}{access}Select(it => it.Value).ToList()") } else { format!("{name}{access}Value") }
}
