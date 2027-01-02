//! What the help of the command line says.

use utopia_openapi::model::{Operation, Parameter, Shared, Tag};

use super::{command, flag::Kind};
use crate::{Endpoint, filters};

const REPEAT: &str = "Repeat the flag for each value.";

/// Commands that the main help screen lists together.
pub struct Group {
    /// The heading.
    pub title: &'static str,
    /// Whether it is greyed out.
    pub dim: bool,
    /// The commands.
    pub commands: &'static [&'static str],
}

/// The commands of the main help screen, as they are typed. A command that is
/// in no group is listed after them.
pub const GROUPS: &[Group] = &[
    Group {
        title: "GET STARTED",
        dim: false,
        commands: &["login", "zero", "list-organizations", "list-projects", "init", "pull", "push", "run", "whoami"],
    },
    Group { title: "PROJECT", dim: false, commands: &["organization", "project", "apps", "proxy", "vcs", "webhooks"] },
    Group {
        title: "RESOURCES",
        dim: false,
        commands: &[
            "account",
            "users",
            "teams",
            "tablesdb",
            "storage",
            "functions",
            "sites",
            "messaging",
            "tokens",
            "backups",
            "presences",
        ],
    },
    Group {
        title: "UTILITIES",
        dim: false,
        commands: &[
            "graphql",
            "generate",
            "types",
            "locale",
            "activities",
            "migrations",
            "notifications",
            "oauth2",
            "client",
            "completion",
            "logout",
            "update",
        ],
    },
    Group { title: "DEPRECATED", dim: true, commands: &["databases"] },
];

/// What the main help screen says about a command, which fits on its line.
/// `%title%` is the name of the product.
pub const SUMMARIES: &[(&str, &str)] = &[
    ("login", "Authenticate with your %title% account"),
    ("zero", "Get a working project instantly, no signup"),
    ("list-organizations", "Organizations your session can access"),
    ("list-projects", "Projects your session can access"),
    ("init", "Scaffold a project, function, site, or resource"),
    ("pull", "Pull remote project resources into this directory"),
    ("push", "Push local project resources"),
    ("run", "Run the project locally for development"),
    ("whoami", "Show the currently authenticated account"),
    ("organization", "Manage organization-level projects"),
    ("project", "Usage, variables, and project-level settings"),
    ("apps", "OAuth2 applications, keys, scopes, installations"),
    ("proxy", "Domain configuration beyond DNS"),
    ("vcs", "Connect and manage VCS repositories"),
    ("webhooks", "Project webhooks"),
    ("account", "Manage your own user account"),
    ("users", "Manage project users"),
    ("teams", "Group users to share resource access"),
    ("tablesdb", "Structured tables of rows and columns"),
    ("storage", "Files and buckets"),
    ("functions", "Serverless functions, deployments, and executions"),
    ("sites", "Static and SSR sites and their deployments"),
    ("messaging", "Topics, subscribers, and message delivery"),
    ("tokens", "Resource tokens for secure file access"),
    ("backups", "Backup policies, archives, and restorations"),
    ("presences", "Real-time user presence tracking"),
    ("graphql", "Query and mutate any resource via GraphQL"),
    ("generate", "Generate a type-safe SDK from your project config"),
    ("types", "Generate TypeScript types for your project"),
    ("locale", "Localize your app based on user location"),
    ("activities", "List and inspect project activity events"),
    ("migrations", "Migrate data between services"),
    ("notifications", "Console notifications"),
    ("oauth2", "Authorize apps and issue OAuth2 and OIDC tokens"),
    ("client", "Configure the CLI itself"),
    ("completion", "Generate shell completion scripts"),
    ("logout", "Log out of your %title% account"),
    ("update", "Update the CLI to the latest version"),
    ("databases", "Use `tablesdb` instead"),
];

/// The global flags in the order of the main help screen. Others follow them.
pub const OPTIONS: &[&str] = &[
    "--version",
    "--help",
    "--json",
    "--raw",
    "--show-secrets",
    "--verbose",
    "--force",
    "--all",
    "--id",
    "--config-file",
    "--reason",
    "--report",
];

/// What the command of a method does.
pub fn method(method: &Operation, service: &Tag) -> String {
    let name = method.method_name();
    let description = match (service.name.as_str(), name.as_str()) {
        ("oauth2", "listOrganizations") => "List the organizations the current session can access.",
        ("oauth2", "listProjects") => "List the projects the current session can access.",
        ("graphql", "query") if command::is_graphql(method, service) => "Execute a GraphQL query.",
        ("graphql", "mutation") if command::is_graphql(method, service) => "Execute a GraphQL mutation.",
        _ => &method.description,
    };
    description.to_owned()
}

/// What the flag of a parameter takes.
pub fn parameter(parameter: &Shared<Parameter>, method: &Operation, service: &Tag) -> String {
    if command::is_graphql_input(parameter, method, service) {
        return "Raw GraphQL document, or a JSON request object or array for variables, operation names, or batching."
            .to_owned();
    }
    if Kind::of(parameter.into()) != Kind::StringArray {
        return parameter.description.clone();
    }
    match filters::trim(&parameter.description) {
        "" => REPEAT.to_owned(),
        description if description.ends_with('.') => format!("{description} {REPEAT}"),
        description => format!("{description}. {REPEAT}"),
    }
}
