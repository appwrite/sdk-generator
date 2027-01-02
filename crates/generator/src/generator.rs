use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use indexmap::IndexMap;
use twig_rs::{Array, Environment, Key, Value, loader::FilesystemLoader};
use utopia_openapi::{
    Specification,
    model::{Named, Operation, Schema, Shared},
};

use crate::{
    Api, Endpoint, Error, Exclusions, File, Filters, Language, MethodType, Node, Result, Scope, Settings,
    api::{self, Service},
    node::{list, named},
};

/// Generates the SDK of one language.
pub struct Generator {
    api: Arc<Api>,
    environment: Environment,
    templates: PathBuf,
}

/// What a file is being rendered for. The templates of later files still see
/// the last service, method and model.
#[derive(Default)]
struct Current {
    service: String,
    features: Vec<MethodType>,
    method: Option<Shared<Operation>>,
    definition: String,
}

impl Generator {
    /// A generator with the templates of a directory.
    pub fn new(
        templates: impl Into<PathBuf>,
        specification: Specification,
        language: Box<dyn Language>,
        settings: Settings,
    ) -> Result<Self> {
        let templates = templates.into();
        let api = Arc::new(Api::new(specification, language, settings)?);
        let mut environment = Environment::new();
        environment.set_loader(FilesystemLoader::from_dir(&templates)?);
        environment.add_extension(Filters::new(api.clone())).map_err(twig_rs::Error::runtime)?;
        Ok(Self { api, environment, templates })
    }

    /// Writes the SDK into a directory.
    pub fn generate(&self, target: &Path) -> Result<()> {
        let services = self.api.services();
        let (definitions, request_models) = self.api.models(&services);
        let parameter_enums = self.api.parameter_enums(&services);
        let request_enums = self.api.model_enums(&request_models);
        let response_enums = self.api.model_enums(&definitions);
        let enums = self.api.merge_enums(
            [&parameter_enums, &request_enums, &response_enums].into_iter().flatten().cloned().collect::<Vec<_>>(),
        );

        let mut context = self.context(&services, &definitions);
        context.insert_str("requestEnums", schemas(&parameter_enums));
        context.insert_str("requestModelEnums", schemas(&request_enums));
        context.insert_str("responseEnums", schemas(&response_enums));
        context.insert_str("allEnums", schemas(&enums));
        context.insert_str("requestModels", named(&request_models, schema));

        let mut current = Current::default();
        for file in self.api.language.files() {
            if (file.test && !self.api.settings.test)
                || file.requires.is_some_and(|service| !services.contains_key(service))
            {
                continue;
            }
            let exclude = file.exclude.merge(&self.api.settings.exclude);

            match file.scope {
                Scope::Copy => self.copy(&file.template, &target.join(file.destination.trim_start_matches('/')))?,
                Scope::Default => self.render(&file, target, &context)?,
                Scope::Service => {
                    for (name, service) in &services {
                        self.enter(name, service, &mut current, &mut context);
                        let console = api::is_console_service(name);
                        let methods = if console { &[] } else { api::console_methods(name) };
                        context.insert_str("consoleOnlyMethods", list(methods, |name| (*name).into()));
                        context.insert_str("resourceHeader", self.api.resource_header(name, &service.methods).into());
                        if !self.is_excluded(&exclude, &current) {
                            self.render(&file, target, &context)?;
                        }
                    }
                }
                Scope::Method => {
                    for (name, service) in &services {
                        self.enter(name, service, &mut current, &mut context);
                        for method in &service.methods {
                            context.insert_str("method", Node::Operation(method.clone()).into());
                            current.method = Some(method.clone());
                            if !self.is_excluded(&exclude, &current) {
                                self.render(&file, target, &context)?;
                            }
                        }
                    }
                }
                Scope::Definition => {
                    for (name, definition) in &definitions {
                        context.insert_str("definition", schema(definition));
                        context.insert_str("definitionName", name.as_str().into());
                        current.definition.clone_from(name);
                        if !self.is_excluded(&exclude, &current) {
                            self.render(&file, target, &context)?;
                        }
                    }
                }
                Scope::RequestModel => {
                    for (name, model) in &request_models {
                        context.insert_str("requestModel", schema(model));
                        context.insert_str("requestModelName", name.as_str().into());
                        if !self.is_excluded(&exclude, &current) {
                            self.render(&file, target, &context)?;
                        }
                    }
                }
                Scope::Enum => {
                    for item in &enums {
                        context.insert_str("enum", schema(item));
                        self.render(&file, target, &context)?;
                    }
                }
            }
        }

        // Every file of an SDK is reviewed where its template changes. Appwrite Review still
        // reviews a release, but one too large to show does not lose the approval.
        self.copy("appwrite.review.json", &target.join("appwrite.review.json"))?;
        self.api.language.finish(target, &self.api.settings)
    }

    fn context(&self, services: &IndexMap<String, Service>, definitions: &Named<Shared<Schema>>) -> Array {
        let Api { specification, language, settings, .. } = &*self.api;
        let texts = |values: &IndexMap<String, String>| named(values, |value| value.as_str().into());

        let mut headers = settings.headers.clone();
        if !specification.info.version.is_empty() {
            headers.insert("X-Appwrite-Response-Format".to_owned(), specification.info.version.clone());
        }
        let namespace = match settings.parameter("namespace") {
            "" | "0" => &specification.info.title,
            namespace => namespace,
        };
        let mut about = Array::new();
        about.insert_str("name", language.name().into());
        about.insert_str("params", texts(&language.parameters(settings)));

        let mut context = Array::new();
        context.insert_str("spec", Node::Specification(specification.clone()).into());
        context.insert_str("services", named(services, |service| Node::Tag(service.tag.clone()).into()));
        context.insert_str(
            "clientMethods",
            named(&self.api.client_methods(), |methods| {
                named(methods, |method| Node::Operation(method.clone()).into())
            }),
        );
        context.insert_str("definitions", named(definitions, schema));
        context.insert_str("secretFields", list(self.api.secret_fields(definitions), Value::from));
        context.insert_str(
            "globalHeaders",
            named(&self.api.global_headers(), |scheme| Node::SecurityScheme(scheme.clone()).into()),
        );
        context.insert_str("defaultHeaders", texts(&headers));
        context.insert_str("namespace", namespace.into());
        context.insert_str("endpointDocs", self.api.endpoint_docs().into());
        context.insert_str("language", about.into());
        context.insert_str("sdk", texts(&settings.all()));
        context
    }

    fn enter(&self, name: &str, service: &Service, current: &mut Current, context: &mut Array) {
        let kinds = [MethodType::Upload, MethodType::Location, MethodType::WebAuth];
        name.clone_into(&mut current.service);
        current.features = kinds.into_iter().filter(|kind| self.api.has_type(&service.methods, *kind)).collect();

        let features = kinds.map(|kind| (Key::from(kind.as_str()), current.features.contains(&kind).into()));
        context.insert_str("service", Node::Tag(service.tag.clone()).into());
        context.insert_str("methods", list(&service.methods, |method| Node::Operation(method.clone()).into()));
        context.insert_str("serviceFeatures", Value::array(features.into_iter().collect()));
        context.insert_str("isConsoleOnly", api::is_console_service(name).into());
    }

    fn is_excluded(&self, exclude: &Exclusions, current: &Current) -> bool {
        exclude.has_service(&current.service)
            || current.features.iter().any(|kind| exclude.has_feature(kind.as_str()))
            || exclude.has_definition(&current.definition)
            || current.method.as_ref().is_some_and(|method| {
                exclude.has_method(&method.method_name(), &current.service)
                    || self.api.method_type(method).is_some_and(|kind| exclude.has_type(kind.as_str()))
            })
    }

    fn render(&self, file: &File, target: &Path, context: &Array) -> Result<()> {
        let path = self.environment.create_template(&file.destination)?.render(context)?;
        if path.contains('\0') || path.split(['/', '\\']).any(|part| part == "..") {
            return Err(Error::Destination(path));
        }
        let output = self.environment.load(&file.template)?.render(context)?;
        write(&target.join(path.trim_start_matches('/')), |path| fs::write(path, &output))
    }

    fn copy(&self, template: &str, destination: &Path) -> Result<()> {
        write(destination, |path| fs::copy(self.templates.join(template.trim_start_matches('/')), path).map(drop))
    }
}

fn write(path: &Path, write: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<()> {
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| write(path))
        .map_err(|source| Error::File { path: path.to_owned(), source })
}

fn schema(schema: &Shared<Schema>) -> Value {
    Node::Schema(schema.clone()).into()
}

fn schemas(schemas: &[Shared<Schema>]) -> Value {
    list(schemas, schema)
}
