use std::collections::{HashMap, HashSet, VecDeque};

use indexmap::{IndexMap, IndexSet};
use php_std::value;
use serde_json::{Map, Value};
use utopia_openapi::{
    Specification,
    model::{
        AdditionalProperties, ArraySchema, Composition, Extensions, Kind, MediaType, Named, ObjectSchema, Operation,
        Parameter, ParameterLocation, RequestBody, Response, Schema, SecurityScheme, SecuritySchemeType, Shared,
        StringSchema, Tag,
    },
};

use crate::{
    Endpoint, Error, Language, MethodType, Result, Settings, Subject, case,
    extension::{APPWRITE, Extended, items, present, text},
    safety,
    subject::model_name,
};

/// Services that only the console project has.
const CONSOLE_SERVICES: [&str; 9] = [
    "account",
    "console",
    "domains",
    "locale",
    "manager",
    "notifications",
    "organization",
    "organizations",
    "projects",
];

/// A model of a response, with the values of its properties that select it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Case {
    /// The name of the model.
    pub model: String,
    /// The value of every property that tells it from the other models.
    pub conditions: IndexMap<String, String>,
}

/// A service with the methods an SDK has of it.
#[derive(Debug, Clone)]
pub struct Service {
    /// The name and description.
    pub tag: Shared<Tag>,
    /// The methods.
    pub methods: Vec<Shared<Operation>>,
}

/// The part of a document that one SDK is generated from.
pub struct Api {
    /// The document.
    pub specification: Shared<Specification>,
    /// The language of the SDK.
    pub language: Box<dyn Language>,
    /// What a release decides about the SDK.
    pub settings: Settings,
    operations: IndexMap<String, Vec<Shared<Operation>>>,
    schemas: Index,
}

/// What the document says about a schema where it uses it. Two schemas may look
/// the same, so they are told apart by address, which the document keeps in
/// place.
#[derive(Debug, Default)]
struct Index {
    names: HashMap<usize, String>,
    enums: HashMap<usize, String>,
    required: HashSet<usize>,
    multipart: HashSet<usize>,
}

impl Index {
    fn new(specification: &Specification) -> Self {
        let mut index = Self::default();
        for (model, schema) in &specification.schemas {
            index.names.insert(address(schema), model.clone());
            let Kind::Object(object) = &schema.kind else { continue };
            for (name, property) in &object.properties {
                let subject = Subject::from(property);
                if object.required.contains(name) {
                    index.required.insert(address(property));
                }
                for schema in [Some(property), subject.items(), Some(subject.enum_schema())].into_iter().flatten() {
                    index.names.insert(address(schema), name.clone());
                    index
                        .enums
                        .insert(address(schema), format!("{}{}", case::upper_first(model), case::upper_first(name)));
                }
            }
        }
        for schema in specification.operations().filter_map(|operation| operation.multipart()) {
            if let Kind::Object(object) = &schema.kind {
                index.multipart.extend(object.properties.values().map(address));
            }
        }
        index
    }
}

fn address(schema: &Shared<Schema>) -> usize {
    Shared::as_ptr(schema).addr()
}

impl Api {
    /// Reads the part of a document an SDK is generated from.
    pub fn new(specification: Specification, language: Box<dyn Language>, settings: Settings) -> Result<Self> {
        safety::check(&specification, language.as_ref())?;
        let mut api = Self {
            schemas: Index::new(&specification),
            specification: specification.into(),
            language,
            settings,
            operations: IndexMap::new(),
        };
        api.operations = api.read_operations()?;
        Ok(api)
    }

    /// The services of the SDK by name.
    pub fn services(&self) -> IndexMap<String, Service> {
        self.operations
            .keys()
            .filter_map(|name| {
                let methods = self.methods(name);
                if methods.is_empty() || self.is_service_excluded(name, &methods) {
                    return None;
                }
                let tag = self.specification.tags.get(name).cloned().unwrap_or_else(|| Tag {
                    name: name.clone(),
                    description: String::new(),
                    external_documentation: None,
                    extensions: Extensions::new(),
                });
                Some((name.clone(), Service { tag: tag.into(), methods }))
            })
            .collect()
    }

    /// The methods an SDK has of a service.
    pub fn methods(&self, service: &str) -> Vec<Shared<Operation>> {
        self.operations
            .get(service)
            .into_iter()
            .flatten()
            .filter(|operation| !is_client_method(operation, service) && !self.is_method_excluded(operation, service))
            .cloned()
            .collect()
    }

    /// The methods the client of the SDK has itself, by service and name.
    pub fn client_methods(&self) -> IndexMap<String, IndexMap<String, Shared<Operation>>> {
        let mut methods: IndexMap<String, IndexMap<String, Shared<Operation>>> = IndexMap::new();
        for operation in self.specification.operations().filter(|operation| self.is_available(&operation.extensions)) {
            for service in operation.tags.iter().filter(|service| is_client_method(operation, service)) {
                methods.entry(service.clone()).or_default().insert(operation.method_name(), operation.clone());
            }
        }
        methods
    }

    /// The type of a method.
    pub fn method_type(&self, operation: &Operation) -> Option<MethodType> {
        operation.method_type(&self.specification)
    }

    /// Whether a method has a type.
    pub fn has_type(&self, methods: &[Shared<Operation>], kind: MethodType) -> bool {
        methods.iter().any(|method| self.method_type(method) == Some(kind))
    }

    /// The models of responses, and the models only requests hold. A model
    /// that a response can hold is never one of a request, even if a body
    /// sends it too, so no model is generated twice.
    pub fn models(&self, services: &IndexMap<String, Service>) -> (Named<Shared<Schema>>, Named<Shared<Schema>>) {
        let mut responses: IndexSet<String> = IndexSet::new();
        let mut bodies: IndexSet<String> = IndexSet::new();
        for operation in services.values().flat_map(|service| &service.methods) {
            responses.extend(response_models(operation));
            for parameter in &operation.parameters {
                responses.extend(Subject::from(parameter).models());
            }
            for parameter in body_parameters(operation) {
                bodies.extend(Subject::from(&parameter).models());
            }
        }
        let responses = self.reachable(responses);
        let bodies = self.reachable(bodies);

        let select = |names: &dyn Fn(&str) -> bool| {
            self.specification
                .schemas
                .iter()
                .filter(|(name, _)| names(name))
                .map(|(name, schema)| (name.clone(), schema.clone()))
                .collect()
        };
        (select(&|name| responses.contains(name)), select(&|name| bodies.contains(name) && !responses.contains(name)))
    }

    /// The enumerations the parameters of the methods take.
    pub fn parameter_enums(&self, services: &IndexMap<String, Service>) -> Vec<Shared<Schema>> {
        let parameters: Vec<Shared<Parameter>> = services
            .values()
            .flat_map(|service| &service.methods)
            .flat_map(|operation| self.parameters(operation))
            .collect();
        self.merge_enums(parameters.iter().filter_map(|parameter| self.read_enum(parameter.into())))
    }

    /// The enumerations the properties of models hold.
    pub fn model_enums(&self, models: &Named<Shared<Schema>>) -> Vec<Shared<Schema>> {
        self.merge_enums(
            models
                .values()
                .filter_map(|model| match &model.kind {
                    Kind::Object(object) => Some(object.properties.values()),
                    _ => None,
                })
                .flatten()
                .filter_map(|property| self.read_enum(property.into())),
        )
    }

    /// Joins the enumerations that have the same name.
    pub fn merge_enums(&self, schemas: impl IntoIterator<Item = Shared<Schema>>) -> Vec<Shared<Schema>> {
        struct Merged {
            values: Vec<Value>,
            keys: Vec<String>,
            open: bool,
            default: Value,
        }

        let mut merged: IndexMap<String, Merged> = IndexMap::new();
        for schema in schemas {
            let subject = Subject::from(&schema);
            let name = self.enum_name(subject);
            if name.is_empty() {
                continue;
            }
            let entry = merged.entry(name).or_insert_with(|| Merged {
                values: Vec::new(),
                keys: Vec::new(),
                open: true,
                default: schema.default.clone(),
            });
            entry.open &= subject.is_open_string_enum();
            // An enumeration that several parameters share keeps a default only when they agree on it.
            if entry.default != schema.default {
                entry.default = Value::Null;
            }
            for (index, value) in schema.values.iter().enumerate() {
                if !entry.values.contains(value) {
                    let key = subject.enum_string().and_then(|string| string.enum_keys.get(index)).cloned();
                    entry.keys.push(key.unwrap_or_else(|| text(value)));
                    entry.values.push(value.clone());
                }
            }
        }

        merged
            .into_iter()
            .map(|(name, Merged { values, keys, open, default })| {
                let keys = self
                    .language
                    .enum_keys((&enumeration(name.clone(), values.clone(), keys, open, Value::Null)).into());
                enumeration(name, values, keys, open, default)
            })
            .collect()
    }

    /// The name of an enumeration, or nothing when it is not one.
    pub fn enum_name(&self, subject: Subject<'_>) -> String {
        let schema = subject.enum_schema();
        if schema.values.is_empty() {
            return String::new();
        }
        subject
            .enum_string()
            .and_then(|string| string.enum_name.as_ref())
            .or(schema.title.as_ref())
            .or_else(|| self.schemas.enums.get(&address(schema)))
            .or_else(|| self.schemas.enums.get(&address(subject.schema())))
            .map(String::as_str)
            .or(subject.name())
            .unwrap_or_default()
            .to_owned()
    }

    /// The name of the type of an enumeration, which is that of the parameter
    /// when the enumeration has an empty one.
    pub fn enum_type(&self, subject: Subject<'_>) -> String {
        let name = self.enum_name(subject);
        if name.is_empty() { subject.name().unwrap_or_default().to_owned() } else { name }
    }

    /// The values of an enumeration that the SDK declares as one.
    pub fn enum_values<'a>(&self, subject: Subject<'a>) -> &'a [Value] {
        if subject.is_open_string_enum() && !self.language.keeps_open_enums() {
            return &[];
        }
        &subject.enum_schema().values
    }

    /// Whether the type of a value is an enumeration.
    pub fn uses_enum_type(&self, subject: Subject<'_>) -> bool {
        subject.is_string_enum() && (!subject.is_open_string_enum() || self.language.keeps_open_enums())
    }

    /// The name of the model or property a schema belongs to.
    pub fn schema_name(&self, schema: &Shared<Schema>) -> String {
        self.schemas.names.get(&address(schema)).or(schema.title.as_ref()).cloned().unwrap_or_default()
    }

    /// Whether a parameter must be sent, or a property is always there.
    pub fn is_required(&self, subject: Subject<'_>) -> bool {
        match subject {
            Subject::Parameter(parameter) => parameter.required,
            Subject::Schema(schema) => self.schemas.required.contains(&address(schema)),
        }
    }

    /// Whether a value can be null. A part of a multipart body is there or not,
    /// so it never is.
    pub fn is_nullable(&self, subject: Subject<'_>) -> bool {
        let schema = subject.schema();
        schema.nullable && !self.schemas.multipart.contains(&address(schema))
    }

    /// The example of a value. One that takes strings beyond those it lists
    /// shows the first it lists.
    pub fn example(&self, subject: Subject<'_>) -> String {
        let suggestion = subject.enum_schema().values.first().filter(|value| value.is_string());
        match suggestion {
            Some(suggestion) if subject.is_open_string_enum() => {
                let string = Kind::String(StringSchema::default());
                let schema = if subject.items().is_some() {
                    Schema {
                        example: Value::Array(vec![suggestion.clone()]),
                        kind: Kind::Array(ArraySchema {
                            items: Schema { kind: string, ..Schema::default() }.into(),
                            min_items: None,
                            max_items: None,
                            unique_items: false,
                        }),
                        ..Schema::default()
                    }
                } else {
                    Schema { example: suggestion.clone(), kind: string, ..Schema::default() }
                };
                self.language.example((&Shared::new(schema)).into())
            }
            _ => self.language.example(subject),
        }
    }

    /// The parameters of a method with those of its body, required ones first.
    /// Left out are the path parameters that the client fills in.
    pub fn parameters(&self, operation: &Operation) -> Vec<Shared<Parameter>> {
        let mut parameters: Vec<Shared<Parameter>> = operation
            .parameters
            .iter()
            .filter(|parameter| config_key(parameter, operation).is_empty())
            .cloned()
            .chain(body_parameters(operation))
            .collect();
        parameters.sort_by_key(|parameter| !parameter.required);
        parameters
    }

    /// The names of the properties that hold a secret, sorted, for clients that
    /// redact by name alone. A name that is an ordinary string in another model
    /// is left out, such as `code`, or every one of them would be hidden.
    pub fn secret_fields(&self, models: &Named<Shared<Schema>>) -> Vec<String> {
        let mut secret: HashSet<&String> = HashSet::new();
        let mut plain: HashSet<&String> = HashSet::new();
        for model in models.values() {
            let Kind::Object(object) = &model.kind else { continue };
            for (name, property) in &object.properties {
                let subject = Subject::from(property);
                if subject.is_secret() {
                    secret.insert(name);
                } else if subject.is_string() {
                    plain.insert(name);
                }
            }
        }
        let mut fields: Vec<String> = secret.difference(&plain).map(|name| (*name).clone()).collect();
        fields.sort();
        fields
    }

    /// The security schemes a client sends as headers, by name.
    pub fn global_headers(&self) -> Named<Shared<SecurityScheme>> {
        self.specification
            .security_schemes
            .keys()
            .filter_map(|name| Some((name.clone(), self.security_scheme(name)?)))
            .filter_map(|(name, scheme)| match scheme.kind {
                SecuritySchemeType::ApiKey if scheme.location == Some(ParameterLocation::Header) => {
                    Some((name, scheme.clone().into()))
                }
                SecuritySchemeType::Http if scheme.scheme.as_deref() == Some("bearer") => {
                    Some((name, SecurityScheme { name: Some("Authorization".to_owned()), ..scheme.clone() }.into()))
                }
                _ => None,
            })
            .collect()
    }

    /// The header that names the resource a service acts on, as the security
    /// scheme with the name of the service.
    ///
    /// `/project` and `/organization` hold no ID: they act on what
    /// `X-Appwrite-Project` or `X-Appwrite-Organization` names, and answer 404
    /// without it. Other services only share their name with a scheme, such as
    /// `locale`, so a method of the service has to use it too.
    pub fn resource_header(&self, service: &str, methods: &[Shared<Operation>]) -> Option<String> {
        self.global_headers().into_keys().filter(|name| name.eq_ignore_ascii_case(service)).find(|name| {
            methods.iter().flat_map(|method| &method.security).any(|requirement| requirement.schemes.contains_key(name))
        })
    }

    /// The endpoint for documentation, with placeholders for its variables.
    pub fn endpoint_docs(&self) -> String {
        let servers = &self.specification.servers;
        let Some(server) = servers.iter().find(|server| server.url.contains("{region}")) else {
            return servers.first().map(|server| server.url.clone()).unwrap_or_default();
        };
        let mut endpoint = String::new();
        let mut rest = server.url.as_str();
        while let Some((before, name, after)) = rest
            .split_once('{')
            .and_then(|(before, tail)| tail.split_once('}').map(|(name, after)| (before, name, after)))
        {
            endpoint.push_str(&format!("{before}<{}>", case::upper(name)));
            rest = after;
        }
        endpoint + rest
    }

    /// The headers a method always sends, in the order the SDKs write them.
    pub fn headers(&self, operation: &Operation) -> IndexMap<&'static str, String> {
        let mut headers = IndexMap::new();
        if self.method_type(operation) == Some(MethodType::Graphql) {
            headers.insert("x-sdk-graphql", "true".to_owned());
        }
        let consumes = operation.request_body.as_ref().and_then(|body| body.content.keys().last().cloned());
        let sends = !matches!(operation.method.as_str(), "get" | "head");
        if let Some(consumes) = consumes.or_else(|| sends.then(|| "application/json".to_owned())) {
            headers.insert("content-type", consumes);
        }
        headers.insert("accept", produces(operation).into_iter().collect::<Vec<_>>().join(", "));
        headers
    }

    /// The schemes the document configures for a method by name. An example
    /// leaves out the optional ones. The URL of a location has no headers, so
    /// every scheme becomes a query parameter and none may be left out.
    pub fn auth_schemes(&self, operation: &Operation, optional: bool) -> Named<Shared<SecurityScheme>> {
        let Some(Value::Object(auth)) = operation.extensions.appwrite("auth") else { return Named::new() };
        let auth = match present(auth, self.settings.parameter("platform")) {
            Some(Value::Object(auth)) => auth,
            Some(_) => return Named::new(),
            None => auth,
        };
        let required = operation.required_security_scheme_names();
        let accepted = operation.accepted_security_scheme_names();

        let mut schemes = Named::new();
        let mut paths = Named::new();
        for name in auth.keys() {
            if !optional && accepted.contains(&name.as_str()) && !required.contains(&name.as_str()) {
                continue;
            }
            let Some(scheme) = self.security_scheme(name) else { continue };
            match &scheme.name {
                Some(parameter) if is_path_scheme(scheme) => {
                    paths.insert(case::upper_first(&case::camel(parameter)), scheme.clone().into());
                }
                _ => {
                    schemes.insert(name.clone(), scheme.clone().into());
                }
            }
        }
        schemes.extend(paths);
        schemes
    }

    /// The project header a method accepts.
    pub fn security_headers(&self, operation: &Operation) -> Named<Shared<SecurityScheme>> {
        self.security_schemes(operation, ParameterLocation::Header, |name| name == "Project")
    }

    /// The schemes a method accepts in its query.
    pub fn security_queries(&self, operation: &Operation) -> Named<Shared<SecurityScheme>> {
        self.security_schemes(operation, ParameterLocation::Query, |_| true)
    }

    /// The models a response can hold with what selects them, the most specific
    /// first. A model that two properties select would otherwise be hidden by
    /// one that either of them selects.
    pub fn response_cases(&self, operation: &Operation) -> Result<Vec<Case>> {
        for schema in operation
            .responses
            .values()
            .flat_map(|response| response.content.values())
            .filter_map(|media| media.schema.as_ref())
        {
            let Kind::Composite(composite) = &schema.kind else { continue };
            let mut cases = conditional_cases(schema)?;
            if cases.is_empty()
                && let Some(discriminator) = &composite.discriminator
            {
                cases = discriminator
                    .mapping
                    .iter()
                    .map(|(value, reference)| Case {
                        model: model_name(reference),
                        conditions: IndexMap::from([(discriminator.property_name.clone(), value.clone())]),
                    })
                    .filter(|case| !case.model.is_empty())
                    .collect();
            }
            if !cases.is_empty() {
                cases.sort_by_key(|case| std::cmp::Reverse(case.conditions.len()));
                return Ok(cases);
            }
        }
        Ok(Vec::new())
    }

    fn security_schemes(
        &self,
        operation: &Operation,
        location: ParameterLocation,
        names: impl Fn(&str) -> bool,
    ) -> Named<Shared<SecurityScheme>> {
        operation
            .accepted_security_scheme_names()
            .into_iter()
            .filter(|name| names(name))
            .filter_map(|name| Some((name.to_owned(), self.security_scheme(name)?)))
            .filter(|(_, scheme)| !is_path_scheme(scheme) && scheme.location == Some(location))
            .map(|(name, scheme)| (name, scheme.clone().into()))
            .collect()
    }

    /// The operations by service, with the methods an operation is generated as.
    fn read_operations(&self) -> Result<IndexMap<String, Vec<Shared<Operation>>>> {
        let mut operations: IndexMap<String, Vec<Shared<Operation>>> = IndexMap::new();
        for operation in self.specification.operations().filter(|operation| self.is_available(&operation.extensions)) {
            let operation = self.with_path_config(operation);
            let aliases = operation.extensions.appwrite("methods").and_then(items).unwrap_or_default();
            if aliases.is_empty() {
                for service in &operation.tags {
                    operations.entry(service.clone()).or_default().push(operation.clone());
                }
            }
            for alias in aliases.into_iter().filter_map(Value::as_object) {
                if !self.is_offered(alias.get("platforms")) {
                    continue;
                }
                let services: IndexSet<String> = match present(alias, "namespace") {
                    Some(namespace) => IndexSet::from([text(namespace)]),
                    None => operation.tags.iter().cloned().collect(),
                };
                for service in services {
                    let method = alias_operation(&operation, alias, &service)?;
                    operations.entry(service).or_default().push(method.into());
                }
            }
        }
        Ok(operations)
    }

    /// Whether the platform of the SDK is one that an operation, a method or a
    /// security scheme lists. One that lists none is on every platform.
    fn is_offered(&self, platforms: Option<&Value>) -> bool {
        let platform = self.settings.parameter("platform");
        platform.is_empty()
            || platforms.and_then(items).is_none_or(|platforms| platforms.into_iter().any(|name| name == platform))
    }

    fn is_available(&self, extensions: &Extensions) -> bool {
        self.is_offered(extensions.appwrite("platforms"))
    }

    fn security_scheme(&self, name: &str) -> Option<&SecurityScheme> {
        self.specification.security_schemes.get(name).filter(|scheme| self.is_available(&scheme.extensions))
    }

    /// Writes the path parameters that the client fills in as `x-appwrite.config`,
    /// the parameter with the key of its value. Older documents say the same with
    /// security schemes that are sent in the path.
    fn with_path_config(&self, operation: &Shared<Operation>) -> Shared<Operation> {
        let appwrite = match operation.extensions.get(APPWRITE) {
            None | Some(Value::Null) => Map::new(),
            Some(Value::Object(appwrite)) => appwrite.clone(),
            Some(Value::Array(items)) if items.is_empty() => Map::new(),
            Some(_) => return operation.clone(),
        };
        if present(&appwrite, "config").is_some_and(|config| *config != Value::Array(Vec::new())) {
            return operation.clone();
        }

        let mut config = Map::new();
        for name in operation.accepted_security_scheme_names() {
            let Some(scheme) = self.security_scheme(name).filter(|scheme| is_path_scheme(scheme)) else { continue };
            let value = |key: &str| {
                scheme
                    .extensions
                    .appwrite(key)
                    .map(text)
                    .or_else(|| scheme.name.clone())
                    .unwrap_or_else(|| name.to_owned())
            };
            config.insert(value("param"), Value::from(value("config")));
        }
        if config.is_empty() {
            return operation.clone();
        }

        let mut operation = Operation::clone(operation);
        let mut appwrite = appwrite;
        appwrite.insert("config".to_owned(), Value::Object(config));
        operation.extensions.insert(APPWRITE.to_owned(), Value::Object(appwrite));
        operation.into()
    }

    fn is_service_excluded(&self, name: &str, methods: &[Shared<Operation>]) -> bool {
        let exclude = &self.settings.exclude;
        exclude.has_service(name)
            || [MethodType::Upload, MethodType::Location, MethodType::WebAuth]
                .into_iter()
                .any(|kind| exclude.has_feature(kind.as_str()) && self.has_type(methods, kind))
    }

    fn is_method_excluded(&self, operation: &Operation, service: &str) -> bool {
        let exclude = &self.settings.exclude;
        exclude.has_method(&operation.method_name(), service)
            || self.method_type(operation).is_some_and(|kind| exclude.has_type(kind.as_str()))
            || (!self.language.supports_streams() && operation.is_stream())
            // A method that needs a scheme this SDK does not have can never succeed.
            || operation.required_security_scheme_names().into_iter().any(|name| exclude.has_security(name))
    }

    /// The models that some models lead to, themselves included.
    fn reachable(&self, models: IndexSet<String>) -> HashSet<String> {
        let mut pending: VecDeque<String> = models.into_iter().collect();
        let mut reachable = HashSet::new();
        while let Some(name) = pending.pop_front() {
            if name == "any" || reachable.contains(&name) || self.settings.exclude.has_definition(&name) {
                continue;
            }
            let Some(schema) = self.specification.schemas.get(&name) else { continue };
            pending.extend(Subject::from(schema).dependencies());
            reachable.insert(name);
        }
        reachable
    }

    fn read_enum(&self, subject: Subject<'_>) -> Option<Shared<Schema>> {
        let values = &subject.enum_schema().values;
        if values.is_empty() {
            return None;
        }
        let default = match &subject.schema().default {
            default @ Value::String(_) if values.contains(default) => default.clone(),
            _ => Value::Null,
        };
        Some(enumeration(
            self.enum_name(subject),
            values.clone(),
            self.language.enum_keys(subject),
            subject.is_open_string_enum(),
            default,
        ))
    }
}

/// Whether only the console project has a service.
pub fn is_console_service(name: &str) -> bool {
    CONSOLE_SERVICES.contains(&name)
}

/// The methods only the console project has of a service that every project
/// has. The endpoints that list what an OAuth 2 app can reach refuse others.
pub fn console_methods(service: &str) -> &'static [&'static str] {
    if service == "oauth2" { &["listOrganizations", "listProjects"] } else { &[] }
}

/// The models a response can hold, without the catch-all `any`: one model and
/// `any` are not a union.
pub fn response_models(operation: &Operation) -> Vec<String> {
    operation.response_models().into_iter().filter(|name| name != "any").collect()
}

/// The media types of the responses.
pub fn produces(operation: &Operation) -> IndexSet<String> {
    let produces: IndexSet<String> = operation
        .responses
        .values()
        .flat_map(|response| response.content.keys())
        .filter(|name| !name.is_empty())
        .cloned()
        .collect();
    if produces.is_empty() { IndexSet::from(["application/json".to_owned()]) } else { produces }
}

/// The key of the client configuration that fills in a path parameter, or
/// nothing when the caller passes it.
pub fn config_key(parameter: &Parameter, operation: &Operation) -> String {
    if parameter.location != ParameterLocation::Path {
        return String::new();
    }
    let config = operation.extensions.appwrite("config").and_then(Value::as_object);
    config.and_then(|config| present(config, &parameter.name)).map(text).unwrap_or_default()
}

/// The object a model is, when it is one.
pub fn object<'a>(specification: &'a Specification, model: &str) -> Option<&'a ObjectSchema> {
    match &specification.schemas.get(model)?.kind {
        Kind::Object(object) => Some(object),
        _ => None,
    }
}

/// Whether an object takes properties that it does not list.
pub fn takes_others(object: &ObjectSchema) -> bool {
    !matches!(object.additional_properties, None | Some(AdditionalProperties::Allowed(false)))
}

/// Whether a model takes properties of the user's own, or holds one that does.
/// `any` takes them too, but is not generated.
pub fn is_generic(specification: &Specification, model: &str) -> bool {
    fn visit(specification: &Specification, model: &str, visited: &mut HashSet<String>) -> bool {
        let Some(object) = object(specification, model) else { return false };
        if model == "any" || !visited.insert(model.to_owned()) {
            return false;
        }
        takes_others(object)
            || object
                .properties
                .values()
                .filter_map(|property| Subject::from(property).model())
                .any(|model| visit(specification, &model, visited))
    }
    visit(specification, model, &mut HashSet::new())
}

/// The properties of the body as parameters, in the order they are sent.
pub fn body_parameters(operation: &Operation) -> Vec<Shared<Parameter>> {
    let content = operation.request_body.iter().flat_map(|body| body.content.values());
    content
        .filter_map(|media| media.schema.as_ref())
        .find_map(|schema| match &schema.kind {
            Kind::Object(object) => Some(
                object
                    .properties
                    .iter()
                    .map(|(name, property)| body_parameter(name, property, object.required.contains(name)).into())
                    .collect(),
            ),
            _ => None,
        })
        .unwrap_or_default()
}

/// The parameter that names the file an upload sends, when it sends one.
pub fn upload_id(operation: &Operation) -> Option<Shared<Parameter>> {
    let Kind::Object(object) = &operation.multipart()?.kind else { return None };
    let mut files = object.properties.iter().filter(|(_, property)| is_string(property, true));
    let (Some((name, _)), None) = (files.next(), files.next()) else { return None };
    let name = format!("{name}Id");
    let property = object.properties.get(&name).filter(|property| is_string(property, false))?;
    Some(body_parameter(&name, property, object.required.contains(&name)).into())
}

fn is_string(schema: &Schema, binary: bool) -> bool {
    matches!(schema.kind, Kind::String(_)) && (schema.format.as_deref() == Some("binary")) == binary
}

fn body_parameter(name: &str, schema: &Shared<Schema>, required: bool) -> Parameter {
    Parameter {
        name: name.to_owned(),
        location: ParameterLocation::Query,
        description: schema.description.clone(),
        required,
        deprecated: false,
        allow_empty_value: false,
        schema: Some(schema.clone()),
        content: Named::new(),
        style: None,
        explode: None,
        allow_reserved: false,
        extensions: schema.extensions.clone(),
    }
}

fn is_client_method(operation: &Operation, service: &str) -> bool {
    service == "ping" && operation.method_name() == "get"
}

fn is_path_scheme(scheme: &SecurityScheme) -> bool {
    scheme.extensions.appwrite("location").is_some_and(|location| location == "path")
}

fn enumeration(name: String, values: Vec<Value>, keys: Vec<String>, open: bool, default: Value) -> Shared<Schema> {
    Schema {
        title: Some(name),
        default,
        values,
        kind: Kind::String(StringSchema { enum_keys: keys, open, ..StringSchema::default() }),
        ..Schema::default()
    }
    .into()
}

/// An operation as one of the methods it lists.
fn alias_operation(operation: &Operation, alias: &Map<String, Value>, service: &str) -> Result<Operation> {
    let name = present(alias, "name").map(text);
    let mut appwrite = match operation.extensions.get(APPWRITE) {
        Some(Value::Object(appwrite)) => appwrite.clone(),
        _ => Map::new(),
    };
    appwrite.insert("auth".to_owned(), present(alias, "auth").cloned().unwrap_or_else(|| Value::Array(Vec::new())));
    let deprecated = present(alias, "deprecated");
    match deprecated {
        Some(deprecated) => appwrite.insert("deprecated".to_owned(), deprecated.clone()),
        None => appwrite.shift_remove("deprecated"),
    };
    let mut extensions = operation.extensions.clone();
    extensions.insert(APPWRITE.to_owned(), Value::Object(appwrite));

    Ok(Operation {
        id: format!("{service}{}", case::upper_first(&name.clone().unwrap_or_else(|| operation.method_name()))),
        tags: vec![service.to_owned()],
        summary: name.unwrap_or_else(|| operation.summary.clone()),
        description: present(alias, "description")
            .map(text)
            .filter(|description| !description.is_empty())
            .unwrap_or_else(|| operation.description.clone()),
        deprecated: deprecated.is_some(),
        request_body: operation.request_body.as_ref().map(|body| alias_body(body, alias)),
        responses: alias_responses(operation, alias)?,
        extensions,
        ..operation.clone()
    })
}

fn alias_body(body: &RequestBody, alias: &Map<String, Value>) -> RequestBody {
    let mut body = body.clone();
    let Some(names) = present(alias, "parameters").filter(|names| value::truthy(names)).and_then(items) else {
        return body;
    };
    let required = present(alias, "required").and_then(items).unwrap_or_default();
    for media in body.content.values_mut() {
        let Some(shared) = &mut media.schema else { continue };
        let Kind::Object(object) = &shared.kind else { continue };
        let mut object = object.clone();
        object.properties.retain(|name, _| names.iter().any(|kept| *kept == name));
        object.required =
            required.iter().map(|name| text(name)).filter(|name| object.properties.contains_key(name)).collect();
        *shared = Schema { kind: Kind::Object(object), ..Schema::clone(shared) }.into();
    }
    body
}

fn alias_responses(operation: &Operation, alias: &Map<String, Value>) -> Result<Named<Response>> {
    let Some(descriptors) = present(alias, "responses").and_then(items) else {
        return Ok(operation.responses.clone());
    };
    let media = operation
        .responses
        .values()
        .filter_map(|response| response.content.keys().next())
        .find(|name| !name.is_empty())
        .cloned()
        .unwrap_or_default();

    let mut responses = Named::new();
    for descriptor in descriptors.into_iter().filter_map(Value::as_object) {
        let Some(code) = present(descriptor, "code") else { continue };
        let mut content = Named::new();
        if let Some(model) = present(descriptor, "model") {
            let mut schemas: Vec<Shared<Schema>> = items(model)
                .unwrap_or_else(|| vec![model])
                .into_iter()
                .map(|reference| {
                    Schema { kind: Kind::Reference { reference: text(reference) }, ..Schema::default() }.into()
                })
                .collect();
            let schema = match schemas.pop() {
                Some(schema) if schemas.is_empty() => schema,
                last => {
                    schemas.extend(last);
                    Schema::composite(Composition::OneOf, schemas)
                        .map_err(|error| Error::Specification(error.to_string()))?
                        .into()
                }
            };
            content.insert(
                media.clone(),
                MediaType {
                    schema: Some(schema),
                    example: Value::Null,
                    examples: Named::new(),
                    encoding: Named::new(),
                    extensions: Extensions::new(),
                },
            );
        }
        responses.insert(
            text(code),
            Response { description: String::new(), headers: Named::new(), content, extensions: Extensions::new() },
        );
    }
    Ok(responses)
}

fn conditional_cases(schema: &Schema) -> Result<Vec<Case>> {
    let mut cases: Vec<Case> = Vec::new();
    for branch in schema.conditional_references() {
        let model = model_name(&branch.reference);
        if model.is_empty() || cases.iter().any(|case| case.model == model) {
            return Err(Error::Specification(
                "Conditional response references must identify distinct models.".to_owned(),
            ));
        }
        let conditions = branch
            .conditions
            .into_iter()
            .map(|condition| match condition.value {
                Value::String(value) => Ok((condition.property_name, value)),
                _ => Err(Error::Specification("Conditional response literals must be strings.".to_owned())),
            })
            .collect::<Result<IndexMap<_, _>>>()?;
        let overlaps = cases.iter().filter(|case| case.conditions.len() == conditions.len()).any(|case| {
            !conditions.iter().any(|(name, value)| case.conditions.get(name).is_some_and(|existing| existing != value))
        });
        if overlaps {
            return Err(Error::Specification("Conditional response cases overlap at equal specificity.".to_owned()));
        }
        cases.push(Case { model, conditions });
    }
    Ok(cases)
}
