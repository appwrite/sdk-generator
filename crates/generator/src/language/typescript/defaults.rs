//! What a response fills in when the server leaves out a required property.

use std::collections::{HashSet, VecDeque};

use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};
use utopia_openapi::{
    Specification,
    model::{Kind, Operation, Schema, Shared},
};

use super::{
    layout::indent,
    literal::{self, columns, fitted},
};
use crate::{Api, Endpoint, MethodType, node, subject::model_name};

/// Where a response holds a model.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Shape {
    List(Box<Shape>),
    Model(String),
}

impl Shape {
    fn of(schema: &Shared<Schema>, specification: &Specification) -> Option<Self> {
        match &schema.kind {
            Kind::Array(array) => Some(Self::List(Box::new(Self::of(&array.items, specification)?))),
            Kind::Reference { reference } => {
                let name = model_name(reference);
                let object =
                    specification.schemas.get(&name).is_some_and(|model| matches!(model.kind, Kind::Object(_)));
                object.then_some(Self::Model(name))
            }
            _ => None,
        }
    }

    fn model(&self) -> &str {
        match self {
            Self::List(items) => items.model(),
            Self::Model(name) => name,
        }
    }

    fn code(&self) -> Code {
        match self {
            Self::List(items) => Code::Object(IndexMap::from([("items".to_owned(), items.code())])),
            Self::Model(name) => Code::Text(literal::string(name)),
        }
    }
}

#[derive(Debug, Default)]
struct Model {
    defaults: IndexMap<String, Value>,
    properties: IndexMap<String, Shape>,
}

enum Code {
    Object(IndexMap<String, Code>),
    Text(String),
    Value(Value),
}

/// The defaults of every model a response holds, as an object, or nothing when
/// no model has any.
pub fn render(api: &Api, operation: &Operation, level: usize) -> String {
    let specification = &api.specification;
    if matches!(api.method_type(operation), Some(MethodType::Location | MethodType::WebAuth))
        || operation.is_text(specification)
        || operation.is_stream()
    {
        return String::new();
    }

    let shapes: HashSet<Option<Shape>> = operation
        .responses
        .iter()
        .filter(|(status, _)| status.starts_with('2'))
        .flat_map(|(_, response)| response.content.values())
        .filter_map(|media| media.schema.as_ref())
        .map(|schema| Shape::of(schema, specification))
        .collect();
    let mut shapes = shapes.into_iter();
    let (Some(Some(root)), None) = (shapes.next(), shapes.next()) else { return String::new() };

    let models = models(api, &root);
    let filled = filled(&models);
    if !filled.contains(root.model()) {
        return String::new();
    }

    let entries = models
        .iter()
        .filter(|(name, _)| filled.contains(name.as_str()))
        .map(|(name, model)| {
            let defaults: IndexMap<String, Code> =
                model.defaults.iter().map(|(name, value)| (name.clone(), Code::Value(value.clone()))).collect();
            let properties: IndexMap<String, Code> = model
                .properties
                .iter()
                .filter(|(_, shape)| filled.contains(shape.model()))
                .map(|(name, shape)| (name.clone(), shape.code()))
                .collect();
            let branches = [("defaults", defaults), ("properties", properties)];
            let branches = branches
                .into_iter()
                .filter(|(_, branch)| !branch.is_empty())
                .map(|(name, branch)| (name.to_owned(), Code::Object(branch)))
                .collect();
            (name.clone(), Code::Object(branches))
        })
        .collect();
    object(&IndexMap::from([("root".to_owned(), root.code()), ("models".to_owned(), Code::Object(entries))]), level)
}

/// The models a response reaches, nearest first.
fn models(api: &Api, root: &Shape) -> IndexMap<String, Model> {
    let mut models: IndexMap<String, Model> = IndexMap::new();
    let mut pending = VecDeque::from([root.model().to_owned()]);
    while let Some(name) = pending.pop_front() {
        let Some(Kind::Object(object)) = api.specification.schemas.get(&name).map(|model| &model.kind) else {
            continue;
        };
        if models.contains_key(&name) {
            continue;
        }

        let mut model = Model::default();
        for (key, property) in &object.properties {
            let default = api.language.model_default(property.into(), object.required.contains(key));
            if !default.is_null() {
                // PHP reads `{}` as an empty list.
                let default = match node::to_json(&node::json(&default)) {
                    Value::Array(items) if items.is_empty() && !matches!(property.kind, Kind::Array(_)) => {
                        Value::Object(Map::new())
                    }
                    default => default,
                };
                model.defaults.insert(key.clone(), default);
            }
            if let Some(shape) = Shape::of(property, &api.specification) {
                pending.push_back(shape.model().to_owned());
                model.properties.insert(key.clone(), shape);
            }
        }
        models.insert(name, model);
    }
    models
}

/// The models that have a default, or hold one that does.
fn filled(models: &IndexMap<String, Model>) -> IndexSet<&str> {
    let mut filled: IndexSet<&str> =
        models.iter().filter(|(_, model)| !model.defaults.is_empty()).map(|(name, _)| name.as_str()).collect();
    loop {
        let count = filled.len();
        for (name, model) in models {
            if model.properties.values().any(|shape| filled.contains(shape.model())) {
                filled.insert(name);
            }
        }
        if filled.len() == count {
            return filled;
        }
    }
}

fn object(members: &IndexMap<String, Code>, level: usize) -> String {
    let padding = indent(level + 4);
    let lines: Vec<String> = members
        .iter()
        .map(|(name, code)| {
            let name = literal::key(name);
            let code = match code {
                Code::Object(members) => object(members, level + 4),
                Code::Text(text) => text.clone(),
                Code::Value(value) => fitted(value, level + 4, columns(&name) + 2),
            };
            format!("{padding}{name}: {code},")
        })
        .collect();
    format!("{{\n{}\n{}}}", lines.join("\n"), indent(level))
}
