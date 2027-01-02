use std::{any::Any, sync::Arc};

use serde_json::{Number, Value as Json};
use twig_rs::{Array, Key, Object, Value};
use utopia_openapi::{
    Specification,
    model::{
        AdditionalProperties, Composition, Contact, Discriminator, Extensions, HttpMethod, Info, Kind, License,
        MediaType, Named, Operation, Parameter, ParameterLocation, RequestBody, Response, Schema, SecurityRequirement,
        SecurityScheme, SecuritySchemeType, Server, Shared, Tag,
    },
};

use crate::Subject;

/// What the templates see of the document: each model with the properties they
/// read, named as in the document model of `utopia-php/openapi`.
#[derive(Debug, Clone, PartialEq)]
#[expect(missing_docs, reason = "each variant is the model it holds")]
pub enum Node {
    Composition(Composition),
    Contact(Contact),
    Discriminator(Discriminator),
    HttpMethod(HttpMethod),
    Info(Info),
    License(License),
    MediaType(MediaType),
    Operation(Shared<Operation>),
    Parameter(Shared<Parameter>),
    ParameterLocation(ParameterLocation),
    RequestBody(RequestBody),
    Response(Response),
    Schema(Shared<Schema>),
    SecurityRequirement(Shared<SecurityRequirement>),
    SecurityScheme(Shared<SecurityScheme>),
    SecuritySchemeType(SecuritySchemeType),
    Server(Shared<Server>),
    Specification(Shared<Specification>),
    Tag(Shared<Tag>),
}

impl From<Node> for Value {
    fn from(node: Node) -> Self {
        Self::Object(Arc::new(node))
    }
}

impl Node {
    /// The node a template value holds.
    pub fn of(value: &Value) -> Option<&Self> {
        match value {
            Value::Object(object) => object.as_any().downcast_ref(),
            _ => None,
        }
    }

    /// The schema or parameter, when it is one.
    pub fn subject(&self) -> Option<Subject<'_>> {
        match self {
            Self::Parameter(parameter) => Some(parameter.into()),
            Self::Schema(schema) => Some(schema.into()),
            _ => None,
        }
    }
}

impl Object for Node {
    fn type_name(&self) -> &str {
        match self {
            Self::Composition(_) => "Composition",
            Self::Contact(_) => "Contact",
            Self::Discriminator(_) => "Discriminator",
            Self::HttpMethod(_) => "HttpMethod",
            Self::Info(_) => "Info",
            Self::License(_) => "License",
            Self::MediaType(_) => "MediaType",
            Self::Operation(_) => "Operation",
            Self::Parameter(_) => "Parameter",
            Self::ParameterLocation(_) => "ParameterLocation",
            Self::RequestBody(_) => "RequestBody",
            Self::Response(_) => "Response",
            Self::Schema(_) => "Schema",
            Self::SecurityRequirement(_) => "SecurityRequirement",
            Self::SecurityScheme(_) => "SecurityScheme",
            Self::SecuritySchemeType(_) => "SecuritySchemeType",
            Self::Server(_) => "Server",
            Self::Specification(_) => "Specification",
            Self::Tag(_) => "Tag",
        }
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn property(&self, name: &str) -> Option<Value> {
        match self {
            Self::Composition(composition) => (name == "value").then(|| composition.as_str().into()),
            Self::Contact(contact) => match name {
                "name" => Some(contact.name.as_str().into()),
                "url" => Some(contact.url.as_deref().into()),
                "email" => Some(contact.email.as_deref().into()),
                "extensions" => Some(extensions(&contact.extensions)),
                _ => None,
            },
            Self::Discriminator(discriminator) => match name {
                "propertyName" => Some(discriminator.property_name.as_str().into()),
                "mapping" => Some(named(&discriminator.mapping, |model| model.as_str().into())),
                "extensions" => Some(extensions(&discriminator.extensions)),
                _ => None,
            },
            Self::HttpMethod(method) => (name == "value").then(|| method.as_str().into()),
            Self::Info(info) => match name {
                "title" => Some(info.title.as_str().into()),
                "description" => Some(info.description.as_str().into()),
                "version" => Some(info.version.as_str().into()),
                "termsOfService" => Some(info.terms_of_service.as_deref().into()),
                "contact" => Some(info.contact.clone().map(Self::Contact).into()),
                "license" => Some(info.license.clone().map(Self::License).into()),
                "extensions" => Some(extensions(&info.extensions)),
                _ => None,
            },
            Self::License(license) => match name {
                "name" => Some(license.name.as_str().into()),
                "url" => Some(license.url.as_deref().into()),
                "identifier" => Some(license.identifier.as_deref().into()),
                "extensions" => Some(extensions(&license.extensions)),
                _ => None,
            },
            Self::MediaType(media) => match name {
                "schema" => Some(media.schema.clone().map(Self::Schema).into()),
                "example" => Some(json(&media.example)),
                "extensions" => Some(extensions(&media.extensions)),
                _ => None,
            },
            Self::Operation(operation) => operation_property(operation, name),
            Self::Parameter(parameter) => parameter_property(parameter, name),
            Self::ParameterLocation(location) => (name == "value").then(|| location_name(*location).into()),
            Self::RequestBody(body) => match name {
                "description" => Some(body.description.as_str().into()),
                "required" => Some(body.required.into()),
                "content" => Some(content(&body.content)),
                "extensions" => Some(extensions(&body.extensions)),
                _ => None,
            },
            Self::Response(response) => match name {
                "description" => Some(response.description.as_str().into()),
                "content" => Some(content(&response.content)),
                "extensions" => Some(extensions(&response.extensions)),
                _ => None,
            },
            Self::Schema(schema) => schema_property(schema, name),
            Self::SecurityRequirement(requirement) => (name == "schemes")
                .then(|| named(&requirement.schemes, |scopes| list(scopes, |scope| scope.as_str().into()))),
            Self::SecurityScheme(scheme) => match name {
                "type" => Some(Self::SecuritySchemeType(scheme.kind).into()),
                "description" => Some(scheme.description.as_str().into()),
                "name" => Some(scheme.name.as_deref().into()),
                "location" => Some(scheme.location.map(Self::ParameterLocation).into()),
                "scheme" => Some(scheme.scheme.as_deref().into()),
                "bearerFormat" => Some(scheme.bearer_format.as_deref().into()),
                "openIdConnectUrl" => Some(scheme.open_id_connect_url.as_deref().into()),
                "extensions" => Some(extensions(&scheme.extensions)),
                _ => None,
            },
            Self::SecuritySchemeType(kind) => (name == "value").then(|| security_scheme_type_name(*kind).into()),
            Self::Server(server) => match name {
                "url" => Some(server.url.as_str().into()),
                "description" => Some(server.description.as_str().into()),
                "extensions" => Some(extensions(&server.extensions)),
                _ => None,
            },
            Self::Specification(specification) => specification_property(specification, name),
            Self::Tag(tag) => match name {
                "name" => Some(tag.name.as_str().into()),
                "description" => Some(tag.description.as_str().into()),
                "extensions" => Some(extensions(&tag.extensions)),
                _ => None,
            },
        }
    }

    fn compare_to(&self, other: &dyn Object) -> Option<i32> {
        (other.as_any().downcast_ref() == Some(self)).then_some(0)
    }
}

/// A list of values.
pub fn list<T>(items: impl IntoIterator<Item = T>, value: impl FnMut(T) -> Value) -> Value {
    Value::list(items.into_iter().map(value))
}

/// Values by name. A name that is an integer becomes an integer key, as in PHP.
pub fn named<T>(items: &Named<T>, mut value: impl FnMut(&T) -> Value) -> Value {
    Value::array(items.iter().map(|(name, item)| (Key::from_str_normalized(name), value(item))).collect::<Array>())
}

/// A JSON value.
pub fn json(value: &Json) -> Value {
    match value {
        Json::Null => Value::Null,
        Json::Bool(value) => Value::Bool(*value),
        Json::Number(value) => number(value),
        Json::String(value) => value.as_str().into(),
        Json::Array(items) => list(items, json),
        Json::Object(object) => extensions(object),
    }
}

/// A template value as JSON. A part of the document has no JSON.
pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Null | Value::Object(_) => Json::Null,
        Value::Bool(value) => (*value).into(),
        Value::Int(value) => (*value).into(),
        Value::Float(value) => (*value).into(),
        Value::Str(value) => Json::from(&**value),
        Value::Markup(value) => value.content().into(),
        Value::Array(items) if items.is_list() => items.values().map(to_json).collect(),
        Value::Array(items) => Json::Object(
            items
                .iter()
                .map(|(key, value)| {
                    let key = match key {
                        Key::Int(key) => key.to_string(),
                        Key::Str(key) => key.to_string(),
                    };
                    (key, to_json(value))
                })
                .collect(),
        ),
    }
}

fn number(value: &Number) -> Value {
    value.as_i64().map_or_else(|| Value::Float(value.as_f64().unwrap_or_default()), Value::Int)
}

fn extensions(extensions: &Extensions) -> Value {
    Value::array(
        extensions.iter().map(|(name, value)| (Key::from_str_normalized(name), json(value))).collect::<Array>(),
    )
}

fn content(content: &Named<MediaType>) -> Value {
    named(content, |media| Node::MediaType(media.clone()).into())
}

fn operation_property(operation: &Operation, name: &str) -> Option<Value> {
    Some(match name {
        "id" => operation.id.as_str().into(),
        "method" => Node::HttpMethod(operation.method).into(),
        "path" => operation.path.as_str().into(),
        "tags" => list(&operation.tags, |tag| tag.as_str().into()),
        "summary" => operation.summary.as_str().into(),
        "description" => operation.description.as_str().into(),
        "deprecated" => operation.deprecated.into(),
        "parameters" => list(&operation.parameters, |parameter| Node::Parameter(parameter.clone()).into()),
        "requestBody" => operation.request_body.clone().map(Node::RequestBody).into(),
        "responses" => named(&operation.responses, |response| Node::Response(response.clone()).into()),
        "security" => list(&operation.security, |requirement| Node::SecurityRequirement(requirement.clone()).into()),
        "servers" => list(&operation.servers, |server| Node::Server(server.clone()).into()),
        "extensions" => extensions(&operation.extensions),
        _ => return None,
    })
}

fn parameter_property(parameter: &Parameter, name: &str) -> Option<Value> {
    Some(match name {
        "name" => parameter.name.as_str().into(),
        "location" => Node::ParameterLocation(parameter.location).into(),
        "description" => parameter.description.as_str().into(),
        "required" => parameter.required.into(),
        "deprecated" => parameter.deprecated.into(),
        "allowEmptyValue" => parameter.allow_empty_value.into(),
        "schema" => parameter.schema.clone().map(Node::Schema).into(),
        "content" => content(&parameter.content),
        "style" => parameter.style.as_deref().into(),
        "explode" => parameter.explode.into(),
        "allowReserved" => parameter.allow_reserved.into(),
        "extensions" => extensions(&parameter.extensions),
        _ => return None,
    })
}

fn specification_property(specification: &Specification, name: &str) -> Option<Value> {
    Some(match name {
        "info" => Node::Info(specification.info.clone()).into(),
        "servers" => list(&specification.servers, |server| Node::Server(server.clone()).into()),
        "tags" => named(&specification.tags, |tag| Node::Tag(tag.clone().into()).into()),
        "schemas" => named(&specification.schemas, |schema| Node::Schema(schema.clone()).into()),
        "securitySchemes" => {
            named(&specification.security_schemes, |scheme| Node::SecurityScheme(scheme.clone().into()).into())
        }
        "security" => {
            list(&specification.security, |requirement| Node::SecurityRequirement(requirement.clone()).into())
        }
        "extensions" => extensions(&specification.extensions),
        "sourceVersion" => specification.source_version.as_str().into(),
        "jsonSchemaDialect" => specification.json_schema_dialect.as_deref().into(),
        _ => return None,
    })
}

fn schema_property(schema: &Schema, name: &str) -> Option<Value> {
    Some(match name {
        "title" => schema.title.as_deref().into(),
        "description" => schema.description.as_str().into(),
        "nullable" => schema.nullable.into(),
        "default" => json(&schema.default),
        "enum" => list(&schema.values, json),
        "format" => schema.format.as_deref().into(),
        "readOnly" => schema.read_only.into(),
        "writeOnly" => schema.write_only.into(),
        "deprecated" => schema.deprecated.into(),
        "example" => json(&schema.example),
        "extensions" => extensions(&schema.extensions),
        _ => return kind_property(&schema.kind, name),
    })
}

fn kind_property(kind: &Kind, name: &str) -> Option<Value> {
    match kind {
        Kind::Any | Kind::Never | Kind::Boolean => None,
        Kind::Integer(numeric) | Kind::Number(numeric) => Some(match name {
            "minimum" => numeric.minimum.as_ref().map(number).into(),
            "maximum" => numeric.maximum.as_ref().map(number).into(),
            "exclusiveMinimum" => numeric.exclusive_minimum.into(),
            "exclusiveMaximum" => numeric.exclusive_maximum.into(),
            "multipleOf" => numeric.multiple_of.as_ref().map(number).into(),
            _ => return None,
        }),
        Kind::String(string) => Some(match name {
            "minLength" => string.min_length.into(),
            "maxLength" => string.max_length.into(),
            "pattern" => string.pattern.as_deref().into(),
            "enumName" => string.enum_name.as_deref().into(),
            "enumKeys" => list(&string.enum_keys, |key| key.as_str().into()),
            "open" => string.open.into(),
            _ => return None,
        }),
        Kind::Array(array) => Some(match name {
            "items" => Node::Schema(array.items.clone()).into(),
            "minItems" => array.min_items.into(),
            "maxItems" => array.max_items.into(),
            "uniqueItems" => array.unique_items.into(),
            _ => return None,
        }),
        Kind::Object(object) => Some(match name {
            "properties" => named(&object.properties, |property| Node::Schema(property.clone()).into()),
            "required" => list(&object.required, |name| name.as_str().into()),
            "additionalProperties" => match &object.additional_properties {
                None => Value::Null,
                Some(AdditionalProperties::Allowed(allowed)) => (*allowed).into(),
                Some(AdditionalProperties::Schema(schema)) => Node::Schema(schema.clone()).into(),
            },
            "minProperties" => object.min_properties.into(),
            "maxProperties" => object.max_properties.into(),
            _ => return None,
        }),
        Kind::Composite(composite) => Some(match name {
            "composition" => composite.composition.map(Node::Composition).into(),
            "schemas" => list(&composite.schemas, |schema| Node::Schema(schema.clone()).into()),
            "not" => composite.not.clone().map(Node::Schema).into(),
            "discriminator" => composite.discriminator.clone().map(Node::Discriminator).into(),
            _ => return None,
        }),
        Kind::Reference { reference } => (name == "reference").then(|| reference.as_str().into()),
    }
}

/// How a document spells a location.
pub fn location_name(location: ParameterLocation) -> &'static str {
    match location {
        ParameterLocation::Path => "path",
        ParameterLocation::Query => "query",
        ParameterLocation::Header => "header",
        ParameterLocation::Cookie => "cookie",
    }
}

fn security_scheme_type_name(kind: SecuritySchemeType) -> &'static str {
    match kind {
        SecuritySchemeType::ApiKey => "apiKey",
        SecuritySchemeType::Http => "http",
        SecuritySchemeType::OAuth2 => "oauth2",
        SecuritySchemeType::OpenIdConnect => "openIdConnect",
        SecuritySchemeType::MutualTls => "mutualTLS",
    }
}
