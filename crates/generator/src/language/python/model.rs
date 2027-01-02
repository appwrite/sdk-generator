//! Examples of models, for the documentation and the tests of an SDK.

use php_std::json::Flags;
use serde_json::{Map, Value};
use twig_rs::value::php;
use utopia_openapi::{
    Specification,
    model::{Schema, Shared},
};

use super::{Python, boolean, model_name, quoted};
use crate::{
    Language, SchemaType, Subject,
    api::{object, takes_others},
    node, subject,
};

impl Python {
    /// The code that creates a model a request sends.
    pub fn instance_example(self, model: &str, specification: &Specification, service: &str) -> String {
        let arguments: Vec<String> = object(specification, model)
            .into_iter()
            .flat_map(|object| {
                object
                    .properties
                    .iter()
                    .filter(|(name, property)| !is_omitted(property, object.required.contains(*name)))
                    .map(|(_, property)| {
                        let properties = object.properties.iter().map(|(name, property)| (name.clone(), property));
                        let name = self.field_name(property, properties);
                        format!("{name} = {}", self.property_example(property, specification, service))
                    })
            })
            .collect();
        format!("{}({})", model_name(model, service), arguments.join(", "))
    }

    fn property_example(self, property: &Shared<Schema>, specification: &Specification, service: &str) -> String {
        let subject = Subject::from(property);
        let Some(model) = subject.models().into_iter().next() else { return self.example(subject) };
        let example = self.instance_example(&model, specification, service);
        if subject.items().is_some() { format!("[{example}]") } else { example }
    }
}

/// Whether an optional string has nothing to show.
fn is_omitted(property: &Shared<Schema>, required: bool) -> bool {
    let subject = Subject::from(property);
    !required
        && subject.schema_type() == SchemaType::String
        && !subject.is_string_enum()
        && !subject::has_example(&subject.example())
}

/// A response with the properties a model requires. `parents` are the models
/// that hold it, which it does not repeat.
pub fn response(model: &str, specification: &Specification, parents: &mut Vec<String>) -> Value {
    let mut members = Map::new();
    let Some(object) = object(specification, model) else { return members.into() };
    if parents.iter().any(|parent| parent == model) {
        return members.into();
    }

    parents.push(model.to_owned());
    for name in &object.required {
        let Some(property) = object.properties.get(name) else { continue };
        let subject = Subject::from(property);
        let example = Some(subject.example()).filter(subject::has_example);
        let value = match subject.schema_type() {
            SchemaType::Array => Value::Array(Vec::new()),
            // The tests check that the property is there, not what it is.
            SchemaType::Boolean => true.into(),
            SchemaType::File => subject.example(),
            // Models declare every number as a float.
            SchemaType::Integer => php::to_float(&node::json(&example.unwrap_or_else(|| 0.into()))).into(),
            SchemaType::Number => example.unwrap_or_else(|| 0.into()),
            SchemaType::Object => match subject.models().first() {
                Some(model) => response(model, specification, parents),
                None => Map::new().into(),
            },
            SchemaType::String => example
                .or_else(|| subject.enum_schema().values.first().filter(|value| !value.is_null()).cloned())
                .unwrap_or_else(|| "".into()),
        };
        members.insert(name.clone(), value);
    }
    parents.pop();
    members.into()
}

/// The lines that add the properties of the user's own, which a model keeps
/// apart, to the response a test expects.
pub fn expectations(
    model: &str,
    specification: &Specification,
    target: &str,
    parents: &mut Vec<String>,
) -> Vec<String> {
    let mut lines = Vec::new();
    let Some(object) = object(specification, model) else { return lines };
    if parents.iter().any(|parent| parent == model) {
        return lines;
    }
    if takes_others(object) && !object.properties.is_empty() {
        lines.push(format!("{target}['data'] = {{}}"));
    }

    parents.push(model.to_owned());
    for name in &object.required {
        let property = object.properties.get(name).map(Subject::from).filter(|property| property.items().is_none());
        if let Some(model) = property.and_then(Subject::model) {
            let target = format!("{target}[{}]", quoted(name));
            lines.extend(expectations(&model, specification, &target, parents));
        }
    }
    parents.pop();
    lines
}

/// A value with a line for every item and member.
pub fn literal(value: &Value, level: usize) -> String {
    let inner = " ".repeat(level + 4);
    let closing = " ".repeat(level);
    match value {
        Value::Array(items) if !items.is_empty() => {
            let lines: String = items.iter().map(|item| format!("{inner}{},\n", literal(item, level + 4))).collect();
            format!("[\n{lines}{closing}]")
        }
        Value::Object(members) if !members.is_empty() => {
            let lines: String = members
                .iter()
                .map(|(name, member)| {
                    let name = subject::encode(&Value::from(name.as_str()), Flags::UNESCAPED_SLASHES);
                    format!("{inner}{name}: {},\n", literal(member, level + 4))
                })
                .collect();
            format!("{{\n{lines}{closing}}}")
        }
        Value::Bool(value) => boolean(*value).to_owned(),
        Value::Null => "None".to_owned(),
        _ => subject::encode(value, Flags::PRESERVE_ZERO_FRACTION | Flags::UNESCAPED_SLASHES),
    }
}
