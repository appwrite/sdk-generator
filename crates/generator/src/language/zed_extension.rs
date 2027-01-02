use utopia_openapi::Specification;

use super::{Language, Skills};
use crate::{File, Filters, Result, Scope, Subject};

/// The extension for Zed.
#[derive(Debug, Clone, Copy, Default)]
pub struct ZedExtension;

impl Language for ZedExtension {
    fn name(&self) -> &'static str {
        "ZedExtension"
    }

    fn files(&self) -> Vec<File> {
        vec![
            File::new(Scope::Default, "extension.toml", "zed-extension/extension.toml.twig"),
            File::new(Scope::Default, "Cargo.toml", "zed-extension/Cargo.toml.twig"),
            File::new(Scope::Copy, "Cargo.lock", "zed-extension/Cargo.lock"),
            File::new(Scope::Copy, "docs/appwrite-mcp-working.png", "zed-extension/docs/appwrite-mcp-working.png"),
            File::new(Scope::Copy, "docs/appwrite-mcp-write.png", "zed-extension/docs/appwrite-mcp-write.png"),
            File::new(Scope::Default, "src/lib.rs", "zed-extension/src/lib.rs.twig"),
            File::new(Scope::Default, "README.md", "zed-extension/README.md.twig"),
            File::new(Scope::Default, "LICENSE", "plugin/LICENSE.twig"),
        ]
    }

    fn type_name(&self, subject: Subject<'_>, specification: &Specification) -> Result<String> {
        Skills.type_name(subject, specification)
    }

    fn example(&self, subject: Subject<'_>) -> String {
        Skills.example(subject)
    }

    fn add_filters(&self, filters: &mut Filters) {
        Skills::add_name(filters, true);
    }
}
