use utopia_openapi::Specification;

use super::{Language, Skills};
use crate::{File, Filters, Result, Scope, Subject};

/// The plugin for Cursor.
#[derive(Debug, Clone, Copy, Default)]
pub struct CursorPlugin;

impl Language for CursorPlugin {
    fn name(&self) -> &'static str {
        "CursorPlugin"
    }

    fn files(&self) -> Vec<File> {
        let mut files = Skills::skill_files(Skills::prefixed);
        files.extend([
            File::new(Scope::Copy, "logo.svg", "cursor-plugin/logo.svg"),
            File::new(Scope::Default, ".cursor-plugin/plugin.json", "cursor-plugin/plugin.json.twig"),
            File::new(Scope::Default, "commands/deploy-site.md", "plugin/commands/deploy-site.md.twig"),
            File::new(Scope::Default, "commands/deploy-function.md", "plugin/commands/deploy-function.md.twig"),
            File::new(Scope::Default, "rules/review-threads.mdc", "cursor-plugin/rules/review-threads.mdc.twig"),
            File::new(Scope::Default, ".mcp.json", "cursor-plugin/.mcp.json.twig"),
            File::new(Scope::Default, "README.md", "cursor-plugin/README.md.twig"),
            File::new(Scope::Default, "CHANGELOG.md", "cursor-plugin/CHANGELOG.md.twig"),
            File::new(Scope::Default, "LICENSE", "plugin/LICENSE.twig"),
        ]);
        files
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
