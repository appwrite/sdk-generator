use std::{error::Error, path::Path};

use indexmap::IndexMap;
use sdk_generator::{
    Exclusions, Generator, Language, Settings,
    language::{
        ClaudePlugin, Cli, CodexPlugin, CursorPlugin, Dart, DotNet, Go, Graphql, Kotlin, Php, Python, Rest, Ruby, Rust,
        Skills, Swift, TypeScript, ZedExtension,
    },
};
use serde::Deserialize;
use utopia_openapi::Specification;

use crate::probe::Probe;

/// The SDKs to generate, as `tests/parity/matrix.json` lists them.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Matrix {
    headers: IndexMap<String, String>,
    sdk_params: IndexMap<String, String>,
    targets: Vec<Target>,
}

/// An SDK with what a release passes to the generator.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Target {
    id: String,
    language: String,
    #[serde(default, rename = "static")]
    is_static: bool,
    #[serde(default)]
    language_params: IndexMap<String, String>,
    sdk_params: IndexMap<String, String>,
    #[serde(default)]
    exclude: Exclusions,
}

impl Matrix {
    /// The SDK with an ID.
    pub fn target(&self, id: &str) -> Option<&Target> {
        self.targets.iter().find(|target| target.id == id)
    }

    /// Generates an SDK into a directory.
    pub fn generate(
        &self,
        target: &Target,
        specification: &Specification,
        test: bool,
        output: &Path,
    ) -> Result<(), Box<dyn Error>> {
        let mut parameters = self.sdk_params.clone();
        parameters.extend(target.sdk_params.clone());
        let settings = Settings {
            parameters,
            language: target.language_params.clone(),
            headers: self.headers.clone(),
            exclude: target.exclude.clone(),
            test,
        };
        let specification = if target.is_static { strip(specification)? } else { specification.clone() };
        let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates");
        Generator::new(templates, specification, language(&target.language)?, settings)?.generate(output)?;
        Ok(())
    }
}

fn language(name: &str) -> Result<Box<dyn Language>, String> {
    Ok(match name {
        "Android" => Box::new(Kotlin::ANDROID),
        "Apple" => Box::new(Swift::APPLE),
        "ClaudePlugin" => Box::new(ClaudePlugin),
        "CLI" => Box::new(Cli),
        "CodexPlugin" => Box::new(CodexPlugin),
        "CursorPlugin" => Box::new(CursorPlugin),
        "Dart" => Box::new(Dart::SERVER),
        "DotNet" => Box::new(DotNet::SERVER),
        "Flutter" => Box::new(Dart::FLUTTER),
        "Go" => Box::new(Go),
        "GraphQL" => Box::new(Graphql),
        "Kotlin" => Box::new(Kotlin::SERVER),
        "Node" => Box::new(TypeScript::NODE),
        "PHP" => Box::new(Php),
        "Probe" => Box::new(Probe),
        "Python" => Box::new(Python),
        "ReactNative" => Box::new(TypeScript::REACT_NATIVE),
        "REST" => Box::new(Rest),
        "Ruby" => Box::new(Ruby),
        "Rust" => Box::new(Rust),
        "Skills" => Box::new(Skills),
        "Swift" => Box::new(Swift::SWIFT),
        "Unity" => Box::new(DotNet::UNITY),
        "Web" => Box::new(TypeScript::WEB),
        "ZedExtension" => Box::new(ZedExtension),
        _ => return Err(format!("{name} is not ported yet")),
    })
}

/// The document a release generates skills and plugins from, which has no API.
fn strip(specification: &Specification) -> Result<Specification, Box<dyn Error>> {
    let document = serde_json::json!({
        "openapi": "3.0.0",
        "info": {
            "title": "Appwrite",
            "description": "Appwrite backend as a service",
            "version": specification.info.version,
            "license": {
                "name": "BSD-3-Clause",
                "url": "https://raw.githubusercontent.com/appwrite/appwrite/master/LICENSE",
            },
        },
        "paths": {},
    });
    Ok(Specification::parse(&document.to_string())?)
}
