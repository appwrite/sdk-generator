mod files;
mod layout;
mod literal;

use std::{fs, path::Path};

use indexmap::IndexMap;
use php_std::{
    json::{self, Flags},
    value,
};
use serde_json::Value as Json;
use twig_rs::{Value, runtime::Params};
use utopia_openapi::model::{Kind, Operation};

use super::Language;
use crate::{
    Api, Arguments, Endpoint, Error, File, Filters, MethodType, Result, SchemaType, Settings, Subject,
    api::response_models,
    case,
    filters::{WHITESPACE, wrap},
    node, pattern,
    permission::{self, Permission},
    query::{self, Writer},
    subject::{self, model_name},
};

const KEYWORDS: &[&str] = &[
    "abstract", "as", "become", "box", "break", "const", "continue", "crate", "do", "else", "enum", "extern", "false",
    "final", "fn", "for", "if", "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut", "override",
    "priv", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "typeof", "unsafe",
    "unsized", "use", "virtual", "where", "while", "yield", "async", "await", "dyn", "union", "gen", "try", "Self",
];

const OVERRIDES: &[(&str, &str)] = &[
    ("type", "r#type"),
    ("ref", "r#ref"),
    ("move", "r#move"),
    ("static", "r#static"),
    ("const", "r#const"),
    ("struct", "r#struct"),
    ("enum", "r#enum"),
    ("trait", "r#trait"),
    ("impl", "r#impl"),
    ("fn", "r#fn"),
    ("let", "r#let"),
    ("mut", "r#mut"),
    ("use", "r#use"),
    ("pub", "r#pub"),
    ("crate", "r#crate"),
    ("mod", "r#mod"),
    ("super", "r#super"),
    ("self", "r#self"),
    ("where", "r#where"),
    ("async", "r#async"),
    ("gen", "r#gen"),
    ("try", "r#try"),
    ("Self", "r#Self"),
    ("await", "r#await"),
    ("loop", "r#loop"),
    ("while", "r#while"),
    ("for", "r#for"),
    ("if", "r#if"),
    ("else", "r#else"),
    ("match", "r#match"),
    ("return", "r#return"),
    ("break", "r#break"),
    ("continue", "r#continue"),
];

const ANY: &str = "serde_json::Value";
const FILE_EXAMPLE: &str = "InputFile::from_path(\"file.png\")";
const OBJECT_EXAMPLE: &str = "serde_json::json!({})";

/// The SDK in Rust.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rust;

impl Rust {
    fn type_of(self, subject: Subject<'_>, api: &Api) -> String {
        let items = subject.items();
        let listed = |name: String| if items.is_some() { format!("Vec<{name}>") } else { name };
        if api.uses_enum_type(subject) {
            return listed(format!("crate::enums::{}", case::pascal(&api.enum_type(subject))));
        }

        // A list of a union of one model stays untyped.
        let model = match items.map(|items| &items.kind) {
            Some(Kind::Reference { reference }) => Some(model_name(reference)),
            Some(_) => None,
            None => subject.model(),
        };
        if let Some(model) = model {
            let any = model == "any";
            return listed(if any { ANY.to_owned() } else { format!("crate::models::{}", case::pascal(&model)) });
        }

        match (subject.schema_type(), items) {
            (SchemaType::Integer, _) => "i64".to_owned(),
            (SchemaType::Number, _) => "f64".to_owned(),
            (SchemaType::File, _) => "InputFile".to_owned(),
            (SchemaType::String, _) => "String".to_owned(),
            (SchemaType::Boolean, _) => "bool".to_owned(),
            (SchemaType::Array, _) if subject.is_nested_parameter() => "Vec<Vec<String>>".to_owned(),
            (SchemaType::Array, Some(items)) => listed(self.type_of(items.into(), api)),
            (SchemaType::Array | SchemaType::Object, _) => ANY.to_owned(),
        }
    }

    fn return_type(self, operation: &Operation, api: &Api) -> String {
        let text = operation.is_text(&api.specification);
        let result = match api.method_type(operation) {
            _ if text => "String".to_owned(),
            _ if operation.is_stream() => "crate::client::EventStream".to_owned(),
            Some(MethodType::WebAuth) => "String".to_owned(),
            Some(MethodType::Location) => "Vec<u8>".to_owned(),
            _ => match response_models(operation).as_slice() {
                [model] => format!("crate::models::{}", case::pascal(model)),
                [] if !has_content(operation) => "()".to_owned(),
                _ => ANY.to_owned(),
            },
        };
        format!("crate::error::Result<{result}>")
    }

    /// The argument of a parameter in an example.
    fn argument(self, subject: Subject<'_>, package: &str, api: &Api) -> String {
        if subject.omits_example() {
            return "None".to_owned();
        }

        let value = if subject.schema_type() == SchemaType::File {
            let name = case::snake(subject.name().unwrap_or("file"));
            OVERRIDES.iter().find(|(word, _)| *word == name).map_or(name, |(_, replacement)| (*replacement).to_owned())
        } else if let Some(first) = subject.enum_schema().values.first() {
            let name = case::pascal(&api.enum_type(subject));
            let example = subject.example();
            let example = if example.is_null() { first } else { &example };
            let members: Vec<String> = self
                .example_keys(subject, example)
                .iter()
                .filter(|key| !key.is_empty())
                .map(|key| format!("{package}::enums::{name}::{}", case::pascal(key)))
                .collect();
            let members = members.join(", ");
            if subject.items().is_some() { format!("vec![{members}]") } else { members }
        } else {
            self.example(subject)
        };

        match subject {
            Subject::Parameter(parameter) if parameter.required && !subject.schema().nullable => value,
            _ => format!("Some({value})"),
        }
    }

    /// The value of a property that a response leaves out.
    fn default_value(self, property: Subject<'_>, api: &Api) -> String {
        let default = node::to_json(&node::json(&self.model_default(property, true)));
        let json = match &default {
            Json::Array(items) if property.schema_type() == SchemaType::Object => {
                literal::map(items.iter().enumerate().map(|(index, item)| (index.to_string(), item)))
            }
            _ => literal::json(&default),
        };
        match self.type_of(property, api).as_str() {
            "String" => format!("{json}.to_string()"),
            "i64" | "bool" => json,
            "f64" if default.is_f64() => json,
            "f64" => format!("{json}.0"),
            ANY => format!("serde_json::json!({json})"),
            _ => format!("serde_json::from_value(serde_json::json!({json})).unwrap()"),
        }
    }

    fn list_example(self, subject: Subject<'_>, text: &str) -> String {
        if let Some(permissions) = permission::parse(text) {
            let permissions: Vec<String> = permissions.iter().map(permission_example).collect();
            return format!("vec![{}]", permissions.join(", "));
        }
        if let Some(queries) = query::parse(text) {
            return self.list(&queries, "        ");
        }

        let decoded = json::decode_value(text.as_bytes(), 512, Flags::default());
        if let Ok(list @ (Json::Array(_) | Json::Object(_))) = &decoded {
            let items = subject.items().unwrap_or_else(|| subject.schema()).into();
            let items: Vec<String> = value::array_values(list).map(|item| item_example(item, items)).collect();
            return format!("vec![{}]", items.join(", "));
        }
        let inner = pattern::captures::<1>(r"/^\[(.*)]$/s", text);
        format!("vec![{}]", inner.as_ref().map_or(text, |[inner]| inner))
    }
}

impl Language for Rust {
    fn name(&self) -> &'static str {
        "Rust"
    }

    fn files(&self) -> Vec<File> {
        files::files()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(self.type_of(subject, api))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "vec![]",
                SchemaType::Boolean => "false",
                SchemaType::File => FILE_EXAMPLE,
                SchemaType::Integer | SchemaType::Number => "0",
                SchemaType::Object => OBJECT_EXAMPLE,
                SchemaType::String => "\"\"",
            }
            .to_owned();
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => self.list_example(subject, &text),
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::File => FILE_EXAMPLE.to_owned(),
            SchemaType::Integer | SchemaType::Number => text,
            SchemaType::Object => OBJECT_EXAMPLE.to_owned(),
            SchemaType::String => literal::slashed(&text),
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

    /// The name of the crate is the namespace unless it is set.
    fn parameters(&self, settings: &Settings) -> IndexMap<String, String> {
        let mut parameters = settings.language.clone();
        if !parameters.contains_key("cratePackage") {
            let namespace = parameters.get("namespace").filter(|name| !matches!(name.as_str(), "" | "0"));
            let package = namespace.map_or("appwrite", String::as_str).to_owned();
            parameters.insert("cratePackage".to_owned(), package);
        }
        parameters
    }

    fn add_filters(&self, filters: &mut Filters) {
        add_layouts(filters);
        add_types(filters, *self);
        add_text(filters);
    }

    /// Removes the module that `src/query/mod.rs` replaced. Rust refuses a
    /// crate with both.
    fn finish(&self, target: &Path, _settings: &Settings) -> Result<()> {
        let legacy = target.join("src/query.rs");
        if legacy.is_file() && target.join("src/query").is_dir() {
            fs::remove_file(&legacy).map_err(|source| Error::File { path: legacy, source })?;
        }
        Ok(())
    }
}

impl Writer for Rust {
    fn string(&self, value: &str) -> String {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    }

    fn call(&self, method: &str, arguments: &str) -> String {
        let method = case::lower(&pattern::replace("/(?<!^)[A-Z]/", "_$0", method));
        format!("Query::{method}({arguments}).to_string()")
    }

    fn values(&self, values: &str) -> String {
        format!("vec![{values}]")
    }

    fn delimiters(&self) -> (&'static str, &'static str) {
        ("vec![", "]")
    }

    fn trailing_comma(&self) -> bool {
        true
    }
}

fn add_layouts(filters: &mut Filters) {
    filters.add_safe("rustfmtFn", &["params", "indent", "prefix", "returnType"], |_, arguments| {
        let [prefix, result] = [arguments.text(2)?, arguments.text(3)?];
        Ok(layout::function(level(arguments, 1), &prefix, &arguments.texts(0)?, &result).into())
    });
    let parameters = Params::new().req("args").req("indent").req("callee").opt("terminator", ";");
    filters.insert("rustfmtCall", parameters, true, |_, arguments| {
        let [callee, terminator] = [arguments.text(2)?, arguments.text(3)?];
        Ok(layout::call(level(arguments, 1), &callee, &arguments.texts(0)?, &terminator).into())
    });
    filters.add_safe("rustfmtClientAwait", &["args", "indent", "method"], |_, arguments| {
        Ok(layout::request(level(arguments, 1), &arguments.text(2)?, &arguments.texts(0)?).into())
    });
    filters.add_safe("rustfmtPath", &["replaces", "indent", "path"], |_, arguments| {
        let calls = arguments.texts(0)?;
        let replacements: Option<Vec<_>> = calls.iter().map(|call| layout::Replacement::parse(call)).collect();
        let replacements = replacements.ok_or_else(|| arguments.invalid("calls to replace"))?;
        Ok(layout::path(level(arguments, 1), &arguments.text(2)?, &replacements).into())
    });
    filters.add_safe("rustfmtMatchArm", &["value", "indent", "pattern"], |_, arguments| {
        Ok(layout::arm(level(arguments, 1), &arguments.text(2)?, &arguments.text(0)?).into())
    });
    let parameters = Params::new().req("rhs").req("indent").req("lhs").opt("terminator", ";");
    filters.insert("rustfmtAssign", parameters, true, |_, arguments| {
        let [value, name, terminator] = [arguments.text(0)?, arguments.text(2)?, arguments.text(3)?];
        Ok(layout::assignment(level(arguments, 1), &name, &value, &terminator).into())
    });
    filters.add_safe("rustfmtChain", &["suffix", "indent", "receiver"], |_, arguments| {
        Ok(layout::chain(level(arguments, 1), &arguments.text(2)?, &arguments.text(0)?).into())
    });
    filters.add_safe("rustfmtHeaderInsert", &["valueExpr", "indent", "key"], |_, arguments| {
        Ok(layout::header(level(arguments, 1), &arguments.text(2)?, arguments.text(0)?).into())
    });
}

fn add_types(filters: &mut Filters, language: Rust) {
    let typed = |subject: &'static str| Params::new().req(subject).opt("spec", Value::Null).opt("generic", ANY);
    filters.insert("propertyType", typed("property"), false, move |api, arguments| {
        Ok(language.type_of(arguments.subject(0)?, api).into())
    });
    filters.insert("inputType", typed("property"), false, move |api, arguments| {
        let kind = language.type_of(arguments.subject(0)?, api);
        Ok(match kind.as_str() {
            "String" => "impl Into<String>".into(),
            "Vec<String>" => "impl IntoIterator<Item = impl Into<String>>".into(),
            _ => kind.into(),
        })
    });
    let parameters = Params::new().req("property").req("paramName").opt("spec", Value::Null);
    filters.insert("paramValue", parameters, true, move |api, arguments| {
        let name = arguments.text(1)?;
        Ok(match language.type_of(arguments.subject(0)?, api).as_str() {
            "String" => format!("{name}.into()"),
            "Vec<String>" => format!("{name}{}", layout::INTO_STRINGS),
            _ => name,
        }
        .into())
    });
    let parameters = Params::new().req("method").req("spec").req("namespace").opt("generic", ANY);
    filters.insert("returnType", parameters, false, move |api, arguments| {
        Ok(language.return_type(arguments.operation(0)?, api).into())
    });
    filters.insert(
        "rustDefault",
        Params::new().req("property").opt("spec", Value::Null),
        true,
        move |api, arguments| Ok(language.default_value(arguments.subject(0)?, api).into()),
    );
    filters.add_safe("docsArgumentExample", &["param", "crateName"], move |api, arguments| {
        Ok(language.argument(arguments.subject(0)?, &arguments.text(1)?, api).into())
    });
}

fn add_text(filters: &mut Filters) {
    filters.insert("rustdocComment", Params::new().req("value").opt("indent", 0), true, |_, arguments| {
        Ok(documentation(&arguments.text(0)?, level(arguments, 1)).into())
    });
    filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::pascal(&arguments.text(0)?).into()));
    filters.add_safe("rustType", &["value"], |_, arguments| {
        Ok(arguments.text(0)?.replace("&lt;", "<").replace("&gt;", ">").into())
    });
    filters.add("rustCrateName", &["value"], |_, arguments| Ok(arguments.text(0)?.replace('-', "_").into()));
    filters.add("stripProtocol", &["value"], |_, arguments| {
        Ok(arguments.text(0)?.replace("https://", "").replace("http://", "").into())
    });
}

fn level(arguments: &Arguments, index: usize) -> usize {
    usize::try_from(arguments.integer(index)).unwrap_or_default()
}

/// Whether any response has a body.
fn has_content(operation: &Operation) -> bool {
    operation.responses.values().flat_map(|response| response.content.keys()).any(|name| !name.is_empty())
}

fn permission_example(permission: &Permission) -> String {
    let Permission { action, role, id, dimension } = permission;
    let (role, dimension) = match (id, role.split_once('/')) {
        (None, Some((role, dimension))) => (role, Some(dimension)),
        _ => (role.as_str(), dimension.as_deref()),
    };
    let id = literal::slashed(id.as_deref().unwrap_or_default());
    let dimension = dimension.map_or("None".to_owned(), |dimension| format!("Some({})", literal::slashed(dimension)));
    let role = match role {
        "any" | "guests" => format!("{role}()"),
        "users" => format!("users({dimension})"),
        "user" | "team" => format!("{role}({id}, {dimension})"),
        "member" | "label" => format!("{role}({id})"),
        _ => format!("from({})", literal::slashed(role)),
    };
    format!("Permission::{action}(Role::{role}).to_string()")
}

/// An item of a list in an example. `items` is the type of the items.
fn item_example(item: &Json, items: Subject<'_>) -> String {
    let text = || value::to_string(item).unwrap_or_else(|| "Array".to_owned());
    let string = || format!("{}.into()", literal::slashed(&text()));
    let json = || format!("serde_json::json!({})", subject::encode(item, Flags::UNESCAPED_SLASHES));
    match (items.schema_type(), item) {
        (SchemaType::Integer | SchemaType::Number, _) => text(),
        (SchemaType::Boolean, _) => value::truthy(item).to_string(),
        (SchemaType::Object, _) => json(),
        (SchemaType::String, _) | (_, Json::String(_)) => string(),
        (_, Json::Bool(item)) => item.to_string(),
        (_, Json::Number(_)) => text(),
        (_, Json::Array(_) | Json::Object(_)) => json(),
        (_, Json::Null) => "serde_json::Value::Null".to_owned(),
    }
}

fn documentation(value: &str, indent: usize) -> String {
    let prefix = format!("{}/// ", " ".repeat(indent));
    let lines: Vec<String> = value
        .trim_matches(WHITESPACE)
        .split('\n')
        .map(|line| match line.trim_matches(WHITESPACE) {
            "" => "///".to_owned(),
            line => format!("/// {}", wrap(line, 75, &prefix)),
        })
        .collect();
    lines.join(&format!("\n{}", " ".repeat(indent)))
}
