use php_std::value;
use twig_rs::Value;
use utopia_openapi::Specification;

use super::Language;
use crate::{File, Filters, Node, Result, Scope, Subject, case};

const LANGUAGES: [&str; 11] =
    ["typescript", "dart", "kotlin", "swift", "php", "python", "ruby", "go", "rust", "dotnet", "cli"];

/// The skills for Appwrite Review, which reviews pull requests on GitHub.
const REVIEWS: [&str; 5] = ["status", "loop", "learn", "setup", "threads"];

/// Agent skills: how to use every SDK, and Appwrite Review.
#[derive(Debug, Clone, Copy, Default)]
pub struct Skills;

impl Skills {
    /// The files of the skills, each in a directory that `directory` names.
    pub fn skill_files(directory: impl Fn(&str) -> String) -> Vec<File> {
        let languages = LANGUAGES.iter().map(|name| ((*name).to_owned(), format!("skills/{name}.md.twig")));
        let reviews = REVIEWS.iter().map(|name| (format!("review-{name}"), format!("skills/review/{name}.md.twig")));
        languages
            .chain(reviews)
            .map(|(name, template)| File::new(Scope::Default, format!("{}/SKILL.md", directory(&name)), template))
            .collect()
    }

    /// Names a directory after the API and the skill.
    pub fn prefixed(name: &str) -> String {
        format!("skills/{{{{ spec.info.title | caseLower }}}}-{name}")
    }

    /// Adds `skillName`, which names a skill as its directory does.
    pub fn add_name(filters: &mut Filters, prefix: bool) {
        filters.add("skillName", &["lang", "spec"], move |_, arguments| {
            let name = arguments.text(0)?;
            Ok(match arguments.node(1)? {
                Node::Specification(specification) if prefix => {
                    Value::from(format!("{}-{name}", case::lower(&specification.info.title)))
                }
                _ => Value::from(name),
            })
        });
    }
}

impl Language for Skills {
    fn name(&self) -> &'static str {
        "Skills"
    }

    fn files(&self) -> Vec<File> {
        let mut files = Self::skill_files(Self::prefixed);
        files.extend([
            File::new(Scope::Default, "README.md", "skills/README.md.twig"),
            File::new(Scope::Default, "CHANGELOG.md", "skills/CHANGELOG.md.twig"),
            File::new(Scope::Default, "LICENSE", "skills/LICENSE.twig"),
            File::new(Scope::Default, "plugin.json", "skills/plugin.json.twig"),
            File::new(Scope::Default, "mcp.json", "skills/mcp.json.twig"),
        ]);
        files
    }

    fn type_name(&self, subject: Subject<'_>, _specification: &Specification) -> Result<String> {
        Ok(subject.schema_type().as_str().to_owned())
    }

    fn example(&self, subject: Subject<'_>) -> String {
        value::to_string(&subject.example()).unwrap_or_default()
    }

    fn add_filters(&self, filters: &mut Filters) {
        Self::add_name(filters, true);
    }
}
