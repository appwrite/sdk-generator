mod claude_plugin;
mod cli;
mod codex_plugin;
mod cursor_plugin;
mod dart;
mod dotnet;
mod go;
mod graphql;
mod kotlin;
mod php;
mod python;
mod rest;
mod ruby;
mod rust;
mod skills;
mod swift;
mod typescript;
mod zed_extension;

pub use claude_plugin::ClaudePlugin;
pub use cli::Cli;
pub use codex_plugin::CodexPlugin;
pub use cursor_plugin::CursorPlugin;
pub use dart::Dart;
pub use dotnet::DotNet;
pub use go::Go;
pub use graphql::Graphql;
pub use kotlin::Kotlin;
pub use php::Php;
pub use python::Python;
pub use rest::Rest;
pub use ruby::Ruby;
pub use rust::Rust;
pub use skills::Skills;
pub use swift::Swift;
pub use typescript::TypeScript;
pub use zed_extension::ZedExtension;

use std::path::Path;

use indexmap::IndexMap;
use php_std::value;
use serde_json::Value;

use crate::{Api, File, Filters, Result, Settings, Subject, case, subject};

/// A language or format an SDK is generated in.
pub trait Language: Send + Sync {
    /// The name the templates see.
    fn name(&self) -> &'static str;

    /// The files of an SDK.
    fn files(&self) -> Vec<File>;

    /// The type of a schema or parameter in this language.
    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String>;

    /// The example of a schema or parameter in this language.
    fn example(&self, subject: Subject<'_>) -> String;

    /// Names that are reserved.
    fn keywords(&self) -> &'static [&'static str] {
        &[]
    }

    /// Names to replace, with their replacements.
    fn overrides(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// Whether the templates can read a stream of server-sent events. An SDK
    /// that cannot leaves out the methods that answer with one, because a
    /// stream read as one JSON document never returns.
    fn supports_streams(&self) -> bool {
        false
    }

    /// Whether a signature names the enumeration of a parameter that takes
    /// other strings too.
    fn keeps_open_enums(&self) -> bool {
        false
    }

    /// The `language.params` of the templates.
    fn parameters(&self, settings: &Settings) -> IndexMap<String, String> {
        settings.language.clone()
    }

    /// Adds the filters and functions only this language has.
    fn add_filters(&self, _filters: &mut Filters) {}

    /// Completes an SDK whose files are written.
    fn finish(&self, _target: &Path, _settings: &Settings) -> Result<()> {
        Ok(())
    }

    /// The name a property gets in the source, when two properties of a model
    /// could end up with the same one.
    fn property_identifier(&self, _name: &str) -> Option<String> {
        None
    }

    /// What a model holds when a response leaves out a required property: an
    /// empty list, or nothing, since an empty object may lack the properties
    /// it requires in turn.
    fn model_default(&self, property: Subject<'_>, required: bool) -> Value {
        let default = &property.schema().default;
        if !required {
            Value::Null
        } else if default.is_null() && property.items().is_some() {
            Value::Array(Vec::new())
        } else {
            default.clone()
        }
    }

    /// A name that is not reserved.
    fn escape_keyword(&self, name: &str) -> String {
        if self.keywords().contains(&name) { format!("x{name}") } else { name.to_owned() }
    }

    /// A name that is valid in source code.
    fn identifier(&self, name: &str) -> String {
        let (prefix, rest) = if name.starts_with('$') { ("$", name.trim_start_matches('$')) } else { ("", name) };
        let word = name.strip_prefix('$').unwrap_or(name);
        if word.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')
            && word.chars().all(|character| character.is_ascii_alphanumeric() || character == '_')
        {
            return name.to_owned();
        }

        let identifier = case::identifier(rest);
        if identifier.starts_with(|first: char| first.is_ascii_alphabetic()) {
            format!("{prefix}{identifier}")
        } else {
            format!("{prefix}x{}", case::upper_first(&identifier))
        }
    }

    /// A name for every value of an enumeration.
    fn enum_keys(&self, subject: Subject<'_>) -> Vec<String> {
        self.default_enum_keys(subject)
    }

    /// A name for every value of an enumeration. A value that has no name that
    /// is valid in source code gets one that no other value has.
    fn default_enum_keys(&self, subject: Subject<'_>) -> Vec<String> {
        let Some(string) = subject.enum_string() else { return Vec::new() };

        let mut keys: Vec<String> = subject
            .enum_schema()
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| match string.enum_keys.get(index) {
                Some(key) if !key.is_empty() => key.clone(),
                _ => value::to_string(value).unwrap_or_default(),
            })
            .collect();
        let identifiers: Vec<String> = keys.iter().map(|key| case::pascal(key)).collect();
        let valid =
            |identifier: &str| !identifier.is_empty() && !identifier.starts_with(|first: char| first.is_ascii_digit());
        let mut used: Vec<String> = identifiers
            .iter()
            .filter(|identifier| valid(identifier))
            .map(|identifier| case::lower(identifier))
            .collect();

        for (index, identifier) in identifiers.iter().enumerate().filter(|(_, identifier)| !valid(identifier)) {
            let base = if identifier.is_empty() { format!("Value{}", index + 1) } else { format!("Value{identifier}") };
            let mut candidate = base.clone();
            let mut suffix = 2;
            while used.contains(&case::lower(&candidate)) {
                candidate = format!("{base}{suffix}");
                suffix += 1;
            }
            used.push(case::lower(&candidate));
            keys[index] = candidate;
        }
        keys
    }

    /// The keys of the values that an example of an enumeration shows: `value`,
    /// or what the example of a list holds. One that is not listed shows as the
    /// first.
    fn example_keys(&self, subject: Subject<'_>, value: &Value) -> Vec<String> {
        let values = &subject.enum_schema().values;
        let keys = self.enum_keys(subject);
        let key = |value: &Value| {
            let index = values.iter().position(|candidate| candidate == value).unwrap_or_default();
            let key = keys.get(index).filter(|key| !key.is_empty()).cloned();
            key.or_else(|| value::to_string(values.get(index)?)).unwrap_or_default()
        };
        if subject.items().is_none() {
            return vec![key(value)];
        }

        let decoded = subject.example().as_str().map(subject::decode).unwrap_or_default();
        let members: Vec<String> = match &decoded {
            Value::Array(_) | Value::Object(_) => value::array_values(&decoded).map(key).collect(),
            _ => Vec::new(),
        };
        if members.is_empty() { values.first().map(key).into_iter().collect() } else { members }
    }

    /// The keys that the example of an enumeration shows, or that of the first
    /// value without one.
    fn enum_examples(&self, subject: Subject<'_>) -> Vec<String> {
        let Some(first) = subject.enum_schema().values.first() else { return Vec::new() };
        let example = subject.example();
        self.example_keys(subject, if subject::has_example(&example) { &example } else { first })
    }

    /// The member of an enumeration that an example uses, or a list of them.
    /// `member` writes one with the name of the enumeration and its key.
    fn enum_example(&self, subject: Subject<'_>, member: &dyn Fn(&str, &str) -> String) -> String {
        let name = case::pascal(subject.enum_title());
        let members: Vec<String> = self.enum_examples(subject).iter().map(|key| member(&name, key)).collect();
        let list = members.join(", ");
        if subject.items().is_some() && !members.is_empty() { format!("[{list}]") } else { list }
    }
}

/// A string in single quotes, for a language that only escapes those and the
/// backslash in it.
fn quoted(value: &str) -> String {
    format!("'{}'", value.replace('\\', r"\\").replace('\'', r"\'"))
}
