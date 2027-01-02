//! Names and values of a document end up in source code. Templates print them
//! as identifiers, since a property of a model is a field in TypeScript, Kotlin
//! and Swift, or between quotes: paths, headers, values of enumerations and the
//! endpoint. None is escaped, so a quote, backslash, `$`, backtick or line
//! break in one would be code in the SDK.

use indexmap::IndexMap;
use php_std::json::Flags;
use serde_json::Value;
use utopia_openapi::{
    Specification,
    model::{AdditionalProperties, Kind, Parameter, ParameterLocation, Schema, Shared},
};

use crate::{
    Error, Language, Result, Subject,
    extension::{Extended, items, text},
    pattern, subject,
};

// The `D` modifier keeps `$` from accepting a final line break.
const NAME: &str = "/^[A-Za-z0-9_-]+$/D";
const FIELD: &str = r"/^\$?[A-Za-z0-9_-]+$/D";
const PATH: &str = r"/^\/[A-Za-z0-9_\/{}.~:@!()+,;=-]*$/D";
const URL: &str = r#"/^https?:\/\/[^\s"'`\\$\p{Cc}\x{2028}\x{2029}]+$/Du"#;
const TITLE: &str = "/^[A-Za-z0-9 _-]+$/D";
const VERSION: &str = "/^[A-Za-z0-9.+_-]*$/D";
const MEDIA: &str = r"/^(?:[A-Za-z0-9!#&*+.^_|~-]+\/[A-Za-z0-9!#&*+.^_|~-]+(?: *; *[A-Za-z0-9!#&*+.^_|~-]+=[A-Za-z0-9!#&*+.^_|~-]+)*)?$/D";

/// What the value of an enumeration may not contain.
const UNSAFE_VALUE: &str = r#"/["'`\\$]|[\p{Cc}\x{2028}\x{2029}]/u"#;

/// What the name of an enumeration may not contain. It is cased into the name
/// of a type, but some templates also print it in a line comment. Documents
/// use titles such as `teams.read` and `Côte d'Ivoire`, so nothing else is
/// refused.
const UNSAFE_ENUM_NAME: &str = r"/[\p{Cc}\x{2028}\x{2029}]/u";

/// Refuses a document whose names or values would not stay names and values in
/// the generated source.
pub fn check(specification: &Specification, language: &dyn Language) -> Result<()> {
    check_value(TITLE, "title", &specification.info.title)?;
    check_value(VERSION, "version", &specification.info.version)?;
    for server in &specification.servers {
        check_value(URL, "server URL", &server.url)?;
    }
    for tag in specification.tags.values() {
        check_value(NAME, "tag", &tag.name)?;
    }
    for (key, scheme) in &specification.security_schemes {
        check_value(NAME, "security scheme", key)?;
        if let Some(name) = &scheme.name {
            check_value(NAME, "security scheme name", name)?;
        }
    }
    for (name, schema) in &specification.schemas {
        check_value(NAME, "schema", name)?;
        check_schema(schema, language)?;
    }
    for (path, item) in &specification.paths {
        check_value(PATH, "path", path)?;
        for parameter in &item.parameters {
            check_parameter(parameter, language)?;
        }
        for operation in item.operations.values() {
            check_value(NAME, "operation ID", &operation.id)?;
            for tag in &operation.tags {
                check_value(NAME, "tag", tag)?;
            }
            for parameter in &operation.parameters {
                check_parameter(parameter, language)?;
            }
            let request = operation.request_body.iter().flat_map(|body| &body.content);
            let responses = operation.responses.values().flat_map(|response| &response.content);
            for (name, media) in request.chain(responses) {
                check_value(MEDIA, "media type", name)?;
                if let Some(schema) = &media.schema {
                    check_schema(schema, language)?;
                }
            }
            for alias in operation.extensions.appwrite("methods").and_then(items).unwrap_or_default() {
                for key in ["name", "namespace"] {
                    if let Some(value) = alias.get(key).filter(|value| !value.is_null()) {
                        check_value(NAME, &format!("method {key}"), &text(value))?;
                    }
                }
            }
        }
    }
    Ok(())
}

fn check_parameter(parameter: &Parameter, language: &dyn Language) -> Result<()> {
    let pattern = if parameter.location == ParameterLocation::Header { NAME } else { FIELD };
    check_value(pattern, "parameter", &parameter.name)?;
    parameter.schema.as_ref().map_or(Ok(()), |schema| check_schema(schema, language))
}

fn check_schema(schema: &Shared<Schema>, language: &dyn Language) -> Result<()> {
    for value in schema.values.iter().filter_map(Value::as_str) {
        if pattern::matches(UNSAFE_VALUE, value) {
            return Err(unsafe_to_generate("enum value", value));
        }
    }
    if !schema.values.is_empty() {
        let own = match &schema.kind {
            Kind::String(string) => string.enum_name.as_ref(),
            _ => None,
        };
        for name in own.into_iter().chain(&schema.title) {
            if pattern::matches(UNSAFE_ENUM_NAME, name) {
                return Err(unsafe_to_generate("enum name", name));
            }
        }
    }

    match &schema.kind {
        Kind::Object(object) => {
            let additional = object.additional_properties.as_ref();
            let mut identifiers: IndexMap<String, &str> = IndexMap::new();
            if !matches!(additional, None | Some(AdditionalProperties::Allowed(false)))
                && let Some(identifier) = language.property_identifier("data")
            {
                identifiers.insert(identifier, "additionalProperties");
            }
            for (name, property) in &object.properties {
                check_value(FIELD, "property", name)?;
                if let Some(identifier) = language.property_identifier(name)
                    && let Some(other) = identifiers.insert(identifier, name)
                {
                    return Err(Error::Specification(format!(
                        "Spec property is not safe to generate: {} has the same identifier as {}",
                        quote(name),
                        quote(other),
                    )));
                }
                check_schema(property, language)?;
            }
            match additional {
                Some(AdditionalProperties::Schema(schema)) => check_schema(schema, language),
                _ => Ok(()),
            }
        }
        Kind::Composite(composite) => composite.schemas.iter().try_for_each(|branch| check_schema(branch, language)),
        _ => Subject::from(schema).items().map_or(Ok(()), |items| check_schema(items, language)),
    }
}

fn check_value(pattern: &str, what: &str, value: &str) -> Result<()> {
    if pattern::matches(pattern, value) { Ok(()) } else { Err(unsafe_to_generate(what, value)) }
}

fn unsafe_to_generate(what: &str, value: &str) -> Error {
    Error::Specification(format!("Spec {what} is not safe to generate: {}", quote(value)))
}

fn quote(value: &str) -> String {
    subject::encode(&Value::from(value), Flags::default())
}
