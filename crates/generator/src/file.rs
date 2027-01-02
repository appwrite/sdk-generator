use crate::Exclusions;

/// What a file is rendered for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Once, without rendering.
    Copy,
    /// Once.
    Default,
    /// Every model a response holds.
    Definition,
    /// Every enumeration.
    Enum,
    /// Every method of every service.
    Method,
    /// Every model only a request holds.
    RequestModel,
    /// Every service.
    Service,
}

/// A file of an SDK.
#[derive(Debug, Clone)]
pub struct File {
    /// What it is rendered for.
    pub scope: Scope,
    /// Its path in the SDK, which is a template too.
    pub destination: String,
    /// The path of its template.
    pub template: String,
    /// The service it needs: without it, the file would name a class that is
    /// not generated.
    pub requires: Option<&'static str>,
    /// Whether only an SDK generated for its tests has it.
    pub test: bool,
    /// What it is not rendered for.
    pub exclude: Exclusions,
}

impl File {
    /// A file that every SDK has.
    pub fn new(scope: Scope, destination: impl Into<String>, template: impl Into<String>) -> Self {
        Self {
            scope,
            destination: destination.into(),
            template: template.into(),
            requires: None,
            test: false,
            exclude: Exclusions::default(),
        }
    }
}
