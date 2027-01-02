mod claude_plugin;
mod codex_plugin;
mod cursor_plugin;
mod graphql;
mod rest;
mod skills;
mod zed_extension;

pub use claude_plugin::ClaudePlugin;
pub use codex_plugin::CodexPlugin;
pub use cursor_plugin::CursorPlugin;
pub use graphql::Graphql;
pub use rest::Rest;
pub use skills::Skills;
pub use zed_extension::ZedExtension;

use php_std::value;
use serde_json::Value;
use utopia_openapi::Specification;

use crate::{File, Filters, Result, Subject, case};

/// A language or format an SDK is generated in.
pub trait Language: Send + Sync {
    /// The name the templates see.
    fn name(&self) -> &'static str;

    /// The files of an SDK.
    fn files(&self) -> Vec<File>;

    /// The type of a schema or parameter in this language.
    fn type_name(&self, subject: Subject<'_>, specification: &Specification) -> Result<String>;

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

    /// Adds the filters only this language has.
    fn add_filters(&self, _filters: &mut Filters) {}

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

    /// A name for every value of an enumeration. A value that has no name that
    /// is valid in source code gets one that no other value has.
    fn enum_keys(&self, subject: Subject<'_>) -> Vec<String> {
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
}
