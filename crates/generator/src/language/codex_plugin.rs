use utopia_openapi::Specification;

use super::{Language, Skills};
use crate::{File, Filters, Result, Scope, Subject};

/// The plugin for Codex.
#[derive(Debug, Clone, Copy, Default)]
pub struct CodexPlugin;

impl Language for CodexPlugin {
    fn name(&self) -> &'static str {
        "CodexPlugin"
    }

    fn files(&self) -> Vec<File> {
        let mut files = Skills::skill_files(|name| {
            format!("plugins/{{{{ spec.info.title | caseLower }}}}/{}", Skills::prefixed(name))
        });
        files.extend([
            File::new(Scope::Default, "plugins/{{ spec.info.title | caseLower }}/.codex-plugin/plugin.json", "codex-plugin/plugin.json.twig"),
            File::new(Scope::Default, ".agents/plugins/marketplace.json", "codex-plugin/marketplace.json.twig"),
            File::new(Scope::Default, "plugins/{{ spec.info.title | caseLower }}/.mcp.json", "codex-plugin/.mcp.json.twig"),
            File::new(Scope::Default, "plugins/{{ spec.info.title | caseLower }}/skills/{{ spec.info.title | caseLower }}-deploy-site/SKILL.md", "plugin/commands/deploy-site.md.twig"),
            File::new(Scope::Default, "plugins/{{ spec.info.title | caseLower }}/skills/{{ spec.info.title | caseLower }}-deploy-function/SKILL.md", "plugin/commands/deploy-function.md.twig"),
            File::new(Scope::Default, "plugins/{{ spec.info.title | caseLower }}/config.toml", "codex-plugin/config.toml.twig"),
            File::new(Scope::Default, "README.md", "codex-plugin/README.md.twig"),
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
        Skills::add_name(filters, true);
    }
}
