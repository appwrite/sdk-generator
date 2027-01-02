use indexmap::IndexMap;

use crate::Exclusions;

const PARAMETERS: [&str; 20] = [
    "namespace",
    "name",
    "description",
    "shortDescription",
    "version",
    "platform",
    "license",
    "licenseContent",
    "gitURL",
    "gitRepo",
    "gitRepoName",
    "gitUserName",
    "coverImage",
    "logo",
    "url",
    "warning",
    "gettingStarted",
    "readme",
    "changelog",
    "examples",
];

/// What a release decides about an SDK.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    /// The `sdk` of the templates: the name, version, repository and texts.
    pub parameters: IndexMap<String, String>,
    /// The `language.params` of the templates, such as the name of the package.
    pub language: IndexMap<String, String>,
    /// The headers every request sends.
    pub headers: IndexMap<String, String>,
    /// What the SDK leaves out.
    pub exclude: Exclusions,
    /// Whether the SDK is generated for its tests.
    pub test: bool,
}

impl Settings {
    /// A parameter, or nothing.
    pub fn parameter(&self, name: &str) -> &str {
        self.parameters.get(name).map_or("", String::as_str)
    }

    /// Every parameter the templates may read, with the ones not set empty.
    pub fn all(&self) -> IndexMap<String, String> {
        let mut parameters: IndexMap<String, String> =
            PARAMETERS.iter().map(|name| ((*name).to_owned(), String::new())).collect();
        parameters.insert("test".to_owned(), if self.test { "true".to_owned() } else { String::new() });
        parameters.extend(self.parameters.clone());
        parameters
    }
}
