//! Which commands a service has beyond one for each method.

use std::sync::LazyLock;

use utopia_openapi::{
    Specification,
    model::{Operation, Parameter, Tag},
};

use crate::{Endpoint, MethodType};

/// What a service acts on when a header names it.
pub struct Scope {
    /// What the messages call it.
    pub label: &'static str,
    /// The variable with its ID.
    pub variable: &'static str,
}

/// The scope that a security scheme gives a service, when it gives one.
pub fn scope(scheme: &str) -> Option<Scope> {
    match scheme {
        "Organization" => Some(Scope { label: "Organization", variable: "organizationId" }),
        "Project" => Some(Scope { label: "Project", variable: "projectId" }),
        _ => None,
    }
}

/// The methods that are commands of their own too. The command of the service
/// stays, hidden from the help.
pub fn promoted(service: &str) -> &'static [&'static str] {
    if service == "oauth2" { &["listOrganizations", "listProjects"] } else { &[] }
}

/// Whether a method is a command of its own too.
pub fn is_promoted(service: &str, method: &str) -> bool {
    promoted(service).contains(&method)
}

/// The helper to call instead of a method that only Cloud serves. It falls
/// back to the console endpoints that a self-hosted server has.
pub fn fallback(service: &str, method: &str) -> Option<&'static str> {
    match (service, method) {
        ("oauth2", "listOrganizations") => Some("listOrganizationsForSession"),
        ("oauth2", "listProjects") => Some("listProjectsForSession"),
        ("organization", "get") => Some("getOrganizationForSession"),
        _ => None,
    }
}

/// The type of a method as its own schemas say it. PHP does not pass the
/// document here, so a body or response behind a `$ref` has no type.
pub fn method_type(method: &Operation) -> Option<MethodType> {
    static EMPTY: LazyLock<Option<Specification>> = LazyLock::new(|| {
        Specification::parse(r#"{"openapi":"3.0.0","info":{"title":"","version":""},"paths":{}}"#).ok()
    });
    method.method_type(EMPTY.as_ref()?)
}

/// Whether a parameter is the request to the GraphQL API, for which a flag
/// takes the query itself too.
pub fn is_graphql_input(parameter: &Parameter, method: &Operation, service: &Tag) -> bool {
    parameter.name == "query" && is_graphql(method, service)
}

/// Whether a method sends a query to the GraphQL API.
pub fn is_graphql(method: &Operation, service: &Tag) -> bool {
    service.name == "graphql" && method_type(method) == Some(MethodType::Graphql)
}
