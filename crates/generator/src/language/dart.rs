mod files;

use php_std::{json::Flags, string, value};
use serde_json::Value as Json;
use twig_rs::Value;

use super::Language;
use crate::{
    Api, File, Filters, Result, SchemaType, Subject, case, node, pattern, permission,
    query::{self, Writer},
    subject,
};

const KEYWORDS: &[&str] = &[
    "abstract",
    "dynamic",
    "implements",
    "show",
    "as",
    "else",
    "import",
    "static",
    "assert",
    "enum",
    "in",
    "super",
    "async",
    "export",
    "interface",
    "switch",
    "await",
    "extends",
    "is",
    "sync",
    "break",
    "external",
    "library",
    "this",
    "case",
    "factory",
    "mixin",
    "throw",
    "catch",
    "false",
    "new",
    "true",
    "class",
    "final",
    "null",
    "try",
    "const",
    "finally",
    "on",
    "typedef",
    "continue",
    "for",
    "operator",
    "var",
    "covariant",
    "Function",
    "part",
    "void",
    "default",
    "get",
    "rethrow",
    "while",
    "deferred",
    "hide",
    "return",
    "with",
    "do",
    "if",
    "set",
    "yield",
    "required",
    "extension",
    "late",
];

/// What every enumeration in Dart has already.
const ENUM_MEMBERS: [&str; 8] =
    ["hashCode", "index", "noSuchMethod", "runtimeType", "toJson", "toString", "value", "values"];

/// An SDK in Dart.
#[derive(Debug, Clone, Copy)]
pub struct Dart {
    name: &'static str,
    files: fn() -> Vec<File>,
}

impl Dart {
    /// The SDK for servers.
    pub const SERVER: Self = Self { name: "Dart", files: files::server };

    /// The SDK for Flutter.
    pub const FLUTTER: Self = Self { name: "Flutter", files: files::flutter };

    /// The code that turns a property of a model into what its map holds.
    fn map_value(self, property: Subject<'_>, name: &str, required: bool, api: &Api) -> String {
        let name = self.escape_keyword(name);
        let access = if required { "." } else { "?." };
        let value = if property.model().is_some() {
            "toMap()"
        } else if api.uses_enum_type(property) {
            "value"
        } else {
            return name;
        };
        if property.items().is_some() {
            format!("{name}{access}map((p) => p.{value}).toList()")
        } else {
            format!("{name}{access}{value}")
        }
    }
}

impl Language for Dart {
    fn name(&self) -> &'static str {
        self.name
    }

    fn files(&self) -> Vec<File> {
        (self.files)()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        let name = api.enum_name(subject);
        Ok(type_of(subject, if name.is_empty() { subject.name().unwrap_or_default() } else { &name }))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]",
                SchemaType::Boolean => "false",
                SchemaType::File => "InputFile(path: './path-to-files/image.jpg', filename: 'image.jpg')",
                SchemaType::Integer | SchemaType::Number => "0",
                SchemaType::Object => "{}",
                SchemaType::String if subject.omits_example() => "null",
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
                    escape_interpolation(&text)
                }
            }
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File | SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object if text == "{}" => text,
            SchemaType::Object => match subject::decode(&text) {
                decoded if !decoded.is_null() => {
                    let json = subject::encode(&decoded, Flags::PRETTY_PRINT | Flags::UNESCAPED_SLASHES);
                    escape_interpolation(&json.replace('\n', "\n    "))
                }
                _ => escape_interpolation(&text),
            },
            SchemaType::String => format!("'{}'", escape_interpolation(&text)),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn overrides(&self) -> &'static [(&'static str, &'static str)] {
        &[
            ("Function", "Func"),
            ("default", "xdefault"),
            ("required", "xrequired"),
            ("async", "xasync"),
            ("enum", "xenum"),
        ]
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn property_identifier(&self, name: &str) -> Option<String> {
        Some(self.escape_keyword(name))
    }

    fn escape_keyword(&self, name: &str) -> String {
        let (prefix, name) = name.strip_prefix('$').map_or(("", name), |name| ("$", name));
        let mut name =
            if pattern::matches(r"/^[A-Za-z_]\w*$/", name) { name.to_owned() } else { case::identifier(name) };
        if name.is_empty() {
            name.push_str("value");
        }
        if name.starts_with(|first: char| first.is_ascii_digit()) || KEYWORDS.contains(&name.as_str()) {
            name.insert(0, 'x');
        }
        format!("{prefix}{name}")
    }

    /// Every value gets a name that no other value and no member of every
    /// enumeration has.
    fn enum_keys(&self, subject: Subject<'_>) -> Vec<String> {
        let mut keys = self.default_enum_keys(subject);
        let reserved: &[&str] = if subject.is_open_string_enum() { &[] } else { &ENUM_MEMBERS };
        let mut used: Vec<String> = Vec::with_capacity(keys.len());
        let mut pending = Vec::new();
        for (index, key) in keys.iter().enumerate() {
            let identifier = self.escape_keyword(&case::identifier(key));
            if reserved.contains(&identifier.as_str()) || used.contains(&identifier) {
                pending.push((index, identifier));
            } else {
                used.push(identifier);
            }
        }

        for (index, identifier) in pending {
            let base = if reserved.contains(&identifier.as_str()) {
                format!("x{}", case::upper_first(&identifier))
            } else {
                identifier
            };
            let mut candidate = base.clone();
            let mut suffix = 2;
            while used.contains(&candidate) {
                candidate = format!("{base}{suffix}");
                suffix += 1;
            }
            used.push(candidate.clone());
            keys[index] = candidate;
        }
        keys
    }

    fn add_filters(&self, filters: &mut Filters) {
        let language = *self;
        filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::identifier(&arguments.text(0)?).into()));
        filters.add_safe("dartString", &["value"], |_, arguments| match arguments.value(0) {
            Value::Array(_) => Err(arguments.invalid("a text")),
            _ => Ok(string_literal(&arguments.text(0)?).into()),
        });
        filters.add_safe("dartDefault", &["property"], |api, arguments| {
            let property = arguments.subject(0)?;
            let default = node::to_json(&node::json(&api.language.model_default(property, true)));
            Ok(match &default {
                Json::Array(items) if items.is_empty() && property.schema_type() == SchemaType::Object => {
                    "<String, dynamic>{}".into()
                }
                Json::Array(items) if property.schema_type() == SchemaType::Object => {
                    map(items.iter().enumerate().map(|(index, item)| (index.to_string(), item))).into()
                }
                _ => literal(&default).into(),
            })
        });
        filters.add("trimLines", &["value"], |_, arguments| {
            Ok(pattern::replace(r"/[ \t]+$/m", "", &arguments.text(0)?).into())
        });
        filters.add("enumExample", &["param"], move |_, arguments| {
            let member =
                |name: &str, key: &str| format!("enums.{name}.{}", language.escape_keyword(&case::identifier(key)));
            Ok(language.enum_example(arguments.subject(0)?, &member).into())
        });
        filters.add_safe("modelToMapValue", &["property", "name", "required"], move |api, arguments| {
            let property = arguments.subject(0)?;
            Ok(language.map_value(property, &arguments.text(1)?, arguments.boolean(2), api).into())
        });
    }
}

impl Writer for Dart {
    fn string(&self, value: &str) -> String {
        format!("'{}'", String::from_utf8_lossy(&string::addcslashes(value.as_bytes(), b"'\\$")))
    }

    fn trailing_comma(&self) -> bool {
        true
    }
}

/// The type of a value, with the name of its enumeration. An enumeration in a
/// list of lists has only the name it declares itself.
fn type_of(subject: Subject<'_>, enumeration: &str) -> String {
    let class = if subject.is_string_enum() && !subject.is_open_string_enum() {
        Some(format!("enums.{}", case::pascal(enumeration)))
    } else {
        subject.model().map(|model| format!("models.{}", case::pascal(&model)))
    };
    if let Some(class) = class {
        return if subject.items().is_some() { format!("List<{class}>") } else { class };
    }

    match subject.schema_type() {
        SchemaType::Array if subject.is_nested_parameter() => "List<List>".to_owned(),
        SchemaType::Array => match subject.items().filter(|_| subject.has_typed_items()) {
            Some(items) => format!("List<{}>", type_of(items.into(), Subject::from(items).enum_title())),
            None => "List".to_owned(),
        },
        SchemaType::Boolean => "bool".to_owned(),
        SchemaType::File => "InputFile".to_owned(),
        SchemaType::Integer => "int".to_owned(),
        SchemaType::Number => "double".to_owned(),
        SchemaType::Object => "Map".to_owned(),
        SchemaType::String => "String".to_owned(),
    }
}

/// Escapes every `$` that is not escaped yet.
fn escape_interpolation(value: &str) -> String {
    value.replace(r"\$", "$").replace('$', r"\$")
}

fn string_literal(value: &str) -> String {
    subject::encode(&value.into(), Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE).replace('$', r"\$")
}

fn literal(value: &Json) -> String {
    match value {
        Json::String(value) => string_literal(value),
        Json::Array(items) => format!("[{}]", items.iter().map(literal).collect::<Vec<_>>().join(", ")),
        Json::Object(members) => map(members.iter().map(|(name, member)| (name.clone(), member))),
        _ => subject::encode(value, Flags::default()),
    }
}

fn map<'a>(members: impl Iterator<Item = (String, &'a Json)>) -> String {
    let members: Vec<String> =
        members.map(|(name, member)| format!("{}: {}", string_literal(&name), literal(member))).collect();
    format!("{{{}}}", members.join(", "))
}
