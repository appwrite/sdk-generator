use serde::Deserialize;

/// What an SDK leaves out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Exclusions {
    /// The services.
    pub services: Vec<ServiceExclusion>,
    /// The methods.
    pub methods: Vec<MethodExclusion>,
    /// The models.
    pub definitions: Vec<DefinitionExclusion>,
}

/// Services to leave out: the one with a name, or those with a feature.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct ServiceExclusion {
    /// The name of the service.
    pub name: Option<String>,
    /// The type of a method, which any service that has one is left out for.
    pub feature: Option<String>,
}

/// Methods to leave out, by any of these.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct MethodExclusion {
    /// The name of the method.
    pub name: Option<String>,
    /// The only service the name is left out of.
    pub service: Option<String>,
    /// The type of the method.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// A security scheme every request of the method needs.
    pub security: Option<String>,
}

/// A model to leave out.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct DefinitionExclusion {
    /// The name of the model.
    pub name: Option<String>,
}

impl Exclusions {
    /// These exclusions and the others.
    pub fn merge(&self, other: &Self) -> Self {
        Self {
            services: [self.services.as_slice(), &other.services].concat(),
            methods: [self.methods.as_slice(), &other.methods].concat(),
            definitions: [self.definitions.as_slice(), &other.definitions].concat(),
        }
    }

    /// Whether a service is left out by its name.
    pub fn has_service(&self, name: &str) -> bool {
        self.services.iter().any(|service| service.name.as_deref() == Some(name))
    }

    /// Whether services with a feature are left out.
    pub fn has_feature(&self, feature: &str) -> bool {
        self.services.iter().any(|service| service.feature.as_deref() == Some(feature))
    }

    /// Whether a method of a service is left out by its name.
    pub fn has_method(&self, name: &str, service: &str) -> bool {
        self.methods.iter().any(|method| {
            method.name.as_deref() == Some(name) && method.service.as_deref().is_none_or(|scope| scope == service)
        })
    }

    /// Whether methods of a type are left out.
    pub fn has_type(&self, kind: &str) -> bool {
        self.methods.iter().any(|method| method.kind.as_deref() == Some(kind))
    }

    /// Whether methods that need a security scheme are left out.
    pub fn has_security(&self, scheme: &str) -> bool {
        self.methods.iter().any(|method| method.security.as_deref() == Some(scheme))
    }

    /// Whether a model is left out.
    pub fn has_definition(&self, name: &str) -> bool {
        self.definitions.iter().any(|definition| definition.name.as_deref() == Some(name))
    }
}
