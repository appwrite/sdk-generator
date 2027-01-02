use utopia_openapi::Specification;

use super::{Language, Skills};
use crate::{File, Filters, Result, Scope, Subject};

/// The plugin for Claude Code.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClaudePlugin;

impl Language for ClaudePlugin {
    fn name(&self) -> &'static str {
        "ClaudePlugin"
    }

    fn files(&self) -> Vec<File> {
        let mut files = Skills::skill_files(|name| format!("skills/{name}"));
        files.extend([
            File::new(Scope::Default, ".claude-plugin/plugin.json", "claude-plugin/plugin.json.twig"),
            File::new(Scope::Default, ".claude-plugin/marketplace.json", "claude-plugin/marketplace.json.twig"),
            File::new(Scope::Default, "commands/deploy-site.md", "plugin/commands/deploy-site.md.twig"),
            File::new(Scope::Default, "commands/deploy-function.md", "plugin/commands/deploy-function.md.twig"),
            File::new(Scope::Default, ".mcp.json", "claude-plugin/.mcp.json.twig"),
            File::new(Scope::Default, "README.md", "claude-plugin/README.md.twig"),
            File::new(Scope::Default, "CHANGELOG.md", "skills/CHANGELOG.md.twig"),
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
        Skills::add_name(filters, false);
    }
}
