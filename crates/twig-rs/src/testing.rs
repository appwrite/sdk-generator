//! Helpers for the test suite of an application: parse every template, report all errors.
//!
//! Template syntax is only checked at first load; one test that loads every template moves failures into `cargo test`.
//!
//! ```
//! use twig_rs::{Environment, testing};
//! let dir = std::env::temp_dir().join(format!("twig-check-doc-{}", std::process::id()));
//! std::fs::create_dir_all(dir.join("pages"))?;
//! std::fs::write(dir.join("pages/ok.twig"), "{{ name|upper }}")?;
//! std::fs::write(dir.join("broken.twig"), "{% if x %}")?;
//!
//! let env = Environment::builder().templates_dir(&dir).build()?;
//! let report = testing::check_templates(&env, &dir).err().expect("one template is broken");
//! assert_eq!(report.issues().len(), 1);
//! assert_eq!(report.issues()[0].name, "broken.twig");
//! assert!(report.to_string().contains("broken.twig"));
//! std::fs::remove_dir_all(&dir)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::env::Environment;
use crate::error::Error;
use std::fmt;
use std::path::Path;

/// A template that did not load.
#[derive(Debug, Clone)]
pub struct TemplateIssue {
    /// The template name (path below the checked directory, `/` separators).
    pub name: String,
    /// What went wrong.
    pub error: Error,
}

/// Every template of a directory that failed to load. `Display` lists them one per line, so
/// `check_templates(&env, "templates").unwrap()` prints all problems at once.
#[derive(Debug, Clone)]
pub struct TemplateErrors {
    issues: Vec<TemplateIssue>,
}

impl TemplateErrors {
    /// The failed templates, sorted by name.
    pub fn issues(&self) -> &[TemplateIssue] {
        &self.issues
    }
}

impl fmt::Display for TemplateErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} template(s) failed to load:", self.issues.len())?;
        for issue in &self.issues {
            write!(f, "\n  {}: {}", issue.name, issue.error)?;
        }
        Ok(())
    }
}

impl std::error::Error for TemplateErrors {}

/// Loads every `*.twig` file below `dir` through `env` and returns all failures, or the number checked.
/// The environment's loader must serve the same directory (names are relative paths with `/`).
/// Only parsing and compiling is checked; `strict_variables` is a render-time check.
pub fn check_templates(env: &Environment, dir: impl AsRef<Path>) -> Result<usize, TemplateErrors> {
    let mut names = Vec::new();
    if let Err(e) = collect(dir.as_ref(), "", &mut names) {
        let error = Error::loader(format!("Cannot read \"{}\": {e}", dir.as_ref().display()));
        return Err(TemplateErrors {
            issues: vec![TemplateIssue {
                name: dir.as_ref().display().to_string(),
                error,
            }],
        });
    }
    names.sort();
    let mut issues = Vec::new();
    for name in &names {
        if let Err(error) = env.load(name) {
            issues.push(TemplateIssue {
                name: name.clone(),
                error,
            });
        }
    }
    if issues.is_empty() {
        Ok(names.len())
    } else {
        Err(TemplateErrors { issues })
    }
}

fn collect(dir: &Path, prefix: &str, out: &mut Vec<String>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(file_name) = entry.file_name().into_string() else {
            continue;
        };
        let name = format!("{prefix}{file_name}");
        if entry.path().is_dir() {
            collect(&entry.path(), &format!("{name}/"), out)?;
        } else if file_name.ends_with(".twig") {
            out.push(name);
        }
    }
    Ok(())
}

/// Parses and compiles the template of a derived struct without rendering it.
#[cfg(feature = "derive")]
pub fn check_derived<T: crate::derive::DerivedTemplate>(env: &Environment) -> Result<(), Error> {
    env.load_derived(T::template()).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_every_broken_template_and_counts_good_ones() {
        let dir = std::env::temp_dir().join(format!("twig-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("ok.twig"), "{{ 1 }}").unwrap();
        std::fs::write(dir.join("a/b/deep.twig"), "{{ 1 }}").unwrap();
        std::fs::write(dir.join("notes.txt"), "{% broken").unwrap();
        let env = Environment::builder().templates_dir(&dir).build().unwrap();
        assert_eq!(check_templates(&env, &dir).unwrap(), 2);

        std::fs::write(dir.join("a/b/bad.twig"), "{% if %}").unwrap();
        std::fs::write(dir.join("unknown.twig"), "{{ x|nosuchfilter }}").unwrap();
        let err = check_templates(&env, &dir).unwrap_err();
        let names: Vec<&str> = err.issues().iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["a/b/bad.twig", "unknown.twig"]);
        let text = err.to_string();
        assert!(text.starts_with("2 template(s) failed"), "{text}");
        assert!(text.contains("nosuchfilter"), "{text}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_directory_is_one_issue() {
        let env = Environment::new();
        let err = check_templates(&env, "/no/such/twig/dir").unwrap_err();
        assert_eq!(err.issues().len(), 1);
        assert!(err.to_string().contains("/no/such/twig/dir"));
    }
}
