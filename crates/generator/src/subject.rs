use std::sync::LazyLock;

use indexmap::IndexSet;
use php_std::json::{self, Flags};
use serde_json::Value;
use utopia_openapi::model::{Kind, Parameter, Schema, Shared, StringSchema};

use crate::node;

static ANY: LazyLock<Shared<Schema>> = LazyLock::new(Shared::default);

/// What a schema is called in the templates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchemaType {
    /// A list.
    Array,
    /// A boolean.
    Boolean,
    /// A string with the format `binary`.
    File,
    /// An integer.
    Integer,
    /// A number.
    Number,
    /// Anything else.
    Object,
    /// A string, or a union of string constants.
    String,
}

impl SchemaType {
    /// The name the templates compare with.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Array => "array",
            Self::Boolean => "boolean",
            Self::File => "file",
            Self::Integer => "integer",
            Self::Number => "number",
            Self::Object => "object",
            Self::String => "string",
        }
    }
}

/// A schema, or the parameter that holds one.
#[derive(Debug, Clone, Copy)]
pub enum Subject<'a> {
    /// A parameter.
    Parameter(&'a Shared<Parameter>),
    /// A schema.
    Schema(&'a Shared<Schema>),
}

impl<'a> From<&'a Shared<Parameter>> for Subject<'a> {
    fn from(parameter: &'a Shared<Parameter>) -> Self {
        Self::Parameter(parameter)
    }
}

impl<'a> From<&'a Shared<Schema>> for Subject<'a> {
    fn from(schema: &'a Shared<Schema>) -> Self {
        Self::Schema(schema)
    }
}

impl<'a> Subject<'a> {
    /// The schema. A parameter without one takes any value.
    pub fn schema(self) -> &'a Shared<Schema> {
        match self {
            Self::Parameter(parameter) => parameter.schema.as_ref().unwrap_or(&ANY),
            Self::Schema(schema) => schema,
        }
    }

    /// The name of the parameter.
    pub fn name(self) -> Option<&'a str> {
        match self {
            Self::Parameter(parameter) => Some(&parameter.name),
            Self::Schema(_) => None,
        }
    }

    /// The schema of the items, when it is a list.
    pub fn items(self) -> Option<&'a Shared<Schema>> {
        match &self.schema().kind {
            Kind::Array(array) => Some(&array.items),
            _ => None,
        }
    }

    /// Whether it is a parameter with a list of lists, which the published SDKs
    /// leave untyped.
    pub fn is_nested_parameter(self) -> bool {
        matches!(self, Self::Parameter(_)) && self.items().is_some_and(|items| matches!(items.kind, Kind::Array(_)))
    }

    /// Whether it is a list whose items have a type that a language can name,
    /// unlike a union or any value.
    pub fn has_typed_items(self) -> bool {
        self.items().is_some_and(|items| match items.kind {
            Kind::Any => false,
            Kind::Composite(_) => Subject::from(items).is_string_enum(),
            _ => true,
        })
    }

    /// The type.
    pub fn schema_type(self) -> SchemaType {
        let schema = self.schema();
        match &schema.kind {
            Kind::String(_) if schema.format.as_deref() == Some("binary") => SchemaType::File,
            Kind::String(_) => SchemaType::String,
            Kind::Composite(_) if self.is_string_enum() => SchemaType::String,
            Kind::Integer(_) => SchemaType::Integer,
            Kind::Number(_) => SchemaType::Number,
            Kind::Boolean => SchemaType::Boolean,
            Kind::Array(_) => SchemaType::Array,
            _ => SchemaType::Object,
        }
    }

    /// The schema that lists the values, which a list keeps in its items and a
    /// union in its branches.
    pub fn enum_schema(self) -> &'a Shared<Schema> {
        let schema = self.items().unwrap_or_else(|| self.schema());
        schema.string_enum().unwrap_or(schema)
    }

    /// What is specific to the strings it lists.
    pub fn enum_string(self) -> Option<&'a StringSchema> {
        match &self.enum_schema().kind {
            Kind::String(string) => Some(string),
            _ => None,
        }
    }

    /// What an example calls the enumeration.
    pub fn enum_title(self) -> &'a str {
        let name = self.enum_string().and_then(|string| string.enum_name.as_deref());
        name.or(self.name()).or(self.enum_schema().title.as_deref()).unwrap_or_default()
    }

    /// Whether it lists strings.
    pub fn is_string_enum(self) -> bool {
        self.enum_string().is_some() && !self.enum_schema().values.is_empty()
    }

    /// Whether it lists strings and takes others too.
    pub fn is_open_string_enum(self) -> bool {
        self.enum_string().is_some_and(|string| string.open)
    }

    /// Whether it is a secret, or a list of secrets. Clients keep these values
    /// out of their output unless asked.
    pub fn is_secret(self) -> bool {
        let schema = self.items().unwrap_or_else(|| self.schema());
        matches!(schema.kind, Kind::String(_)) && schema.format.as_deref() == Some("password")
    }

    /// Whether it is a string, or a list of strings.
    pub fn is_string(self) -> bool {
        matches!(self.items().unwrap_or_else(|| self.schema()).kind, Kind::String(_))
    }

    /// The models it refers to, in first-seen order.
    pub fn models(self) -> IndexSet<String> {
        match &self.schema().kind {
            Kind::Reference { reference } => IndexSet::from([model_name(reference)]),
            Kind::Array(array) => Subject::from(&array.items).models(),
            Kind::Composite(composite) => {
                composite.schemas.iter().flat_map(|schema| Subject::from(schema).models()).collect()
            }
            _ => IndexSet::new(),
        }
    }

    /// The model it refers to, when there is exactly one.
    pub fn model(self) -> Option<String> {
        let models = self.models();
        if models.len() == 1 { models.into_iter().next() } else { None }
    }

    /// Every model it needs, those of its properties included.
    pub fn dependencies(self) -> IndexSet<String> {
        let mut dependencies: IndexSet<String> = self.models().into_iter().filter(|name| !name.is_empty()).collect();
        match &self.schema().kind {
            Kind::Array(array) => dependencies.extend(Subject::from(&array.items).dependencies()),
            Kind::Object(object) => {
                dependencies
                    .extend(object.properties.values().flat_map(|property| Subject::from(property).dependencies()));
            }
            Kind::Composite(composite) => {
                dependencies.extend(composite.schemas.iter().flat_map(|schema| Subject::from(schema).dependencies()));
            }
            _ => {}
        }
        dependencies
    }

    /// The example, with lists and objects written as JSON.
    pub fn example(self) -> Value {
        let example = &self.schema().example;
        let associative = match example {
            Value::Array(_) => holds_object(example),
            Value::Object(_) => true,
            _ => return example.clone(),
        };
        if self.schema_type() == SchemaType::Object && php_std::value::array_len(example) == 0 {
            return Value::from("{}");
        }

        let flags = Flags::UNESCAPED_SLASHES | Flags::UNESCAPED_UNICODE;
        Value::from(if associative {
            encode(example, flags | Flags::PRETTY_PRINT).replace('\n', "\n\t")
        } else {
            encode(example, flags).replace(',', ", ")
        })
    }

    /// Whether an optional string has nothing to show in an example.
    pub fn omits_example(self) -> bool {
        matches!(self, Self::Parameter(parameter) if !parameter.required)
            && self.schema_type() == SchemaType::String
            && !self.is_string_enum()
            && !has_example(&self.example())
    }
}

/// Whether an example shows anything.
pub fn has_example(example: &Value) -> bool {
    !example.is_null() && example != ""
}

/// The name of the model a `$ref` points at.
pub fn model_name(reference: &str) -> String {
    reference.replace("#/components/schemas/", "").replace("#/definitions/", "")
}

/// `json_encode()`. The values come from JSON, so they can be written as JSON.
pub fn encode(value: &Value, flags: Flags) -> String {
    json::encode(&php_std::Value::<php_std::Never>::from_json(value), flags, 512).unwrap_or_default()
}

/// `json_decode()` with arrays for objects, or null when it is not JSON.
pub fn decode(json: &str) -> Value {
    let decoded = json::decode_value(json.as_bytes(), 512, Flags::default()).unwrap_or_default();
    node::to_json(&node::json(&decoded))
}

fn holds_object(value: &Value) -> bool {
    match value {
        Value::Object(_) => true,
        Value::Array(items) => items.iter().any(holds_object),
        _ => false,
    }
}
