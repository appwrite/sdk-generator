use crate::env::Environment;
use std::io;
use std::path::{Path, PathBuf};

/// `Twig\Util\DeprecationCollector`: finds the deprecations templates would trigger by parsing
/// them. Templates with syntax errors are skipped, like upstream.
pub struct DeprecationCollector<'e> {
    env: &'e Environment,
}

impl<'e> DeprecationCollector<'e> {
    /// A collector that parses with the extensions, filters and functions of `env`.
    pub fn new(env: &'e Environment) -> Self {
        Self { env }
    }

    /// The deprecation messages of `(name, code)` templates, in template order.
    pub fn collect<N, C>(&self, templates: impl IntoIterator<Item = (N, C)>) -> Vec<String>
    where
        N: AsRef<str>,
        C: AsRef<str>,
    {
        let mut found = Vec::new();
        for (name, code) in templates {
            let source = crate::Source::new(code.as_ref(), name.as_ref());
            let Ok(stream) = self.env.tokenize(&source) else {
                continue;
            };
            // a syntax error hides this template's deprecations, as in PHP
            if let Ok(module) = self.env.parse_stream(stream) {
                found.extend(module.deprecations().iter().map(ToString::to_string));
            }
        }
        found
    }

    /// Like [`collect`](Self::collect) for every file below `dir` ending in `ext`, in path order;
    /// names are `/`-separated relative paths. Non-UTF-8 files are skipped.
    pub fn collect_dir(&self, dir: &Path, ext: &str) -> io::Result<Vec<String>> {
        let mut files = Vec::new();
        walk(dir, &mut files)?;
        files.sort();
        let mut templates = Vec::new();
        for file in files {
            let name = file
                .strip_prefix(dir)
                .unwrap_or(&file)
                .to_string_lossy()
                .replace('\\', "/");
            if !name.ends_with(ext) {
                continue;
            }
            if let Ok(code) = std::fs::read_to_string(&file) {
                templates.push((name, code));
            }
        }
        Ok(self.collect(templates))
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::env::{DeprecatedCallableInfo, Function};

    fn env() -> Environment {
        let mut env = Environment::new();
        env.add_function(
            Function::new("deprec").deprecated(DeprecatedCallableInfo::new("foo/bar", "1.1")),
        );
        env
    }

    #[test]
    fn collects_function_deprecations_and_skips_syntax_errors() {
        let env = env();
        let c = DeprecationCollector::new(&env);
        let found = c.collect([
            ("ok.twig", "{{ foo }}"),
            ("broken.twig", "{{ "),
            ("deprec.twig", "{{ deprec(\"foo\") }}"),
        ]);
        assert_eq!(
            found,
            ["Since foo/bar 1.1: Twig Function \"deprec\" is deprecated in deprec.twig at line 1."]
        );
    }

    #[test]
    fn collects_from_a_directory_tree() {
        let dir = std::env::temp_dir().join(format!("twig-rs-depcol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(dir.join("sub"));
        let _ = std::fs::write(dir.join("a.twig"), "{{ deprec(1) }}");
        let _ = std::fs::write(dir.join("sub/b.twig"), "{{ deprec(2) }}");
        let _ = std::fs::write(dir.join("c.txt"), "{{ deprec(3) }}");
        let _ = std::fs::write(dir.join("bad.twig"), [0xFF_u8]);
        let env = env();
        let found = DeprecationCollector::new(&env).collect_dir(&dir, ".twig");
        let _ = std::fs::remove_dir_all(&dir);
        let found = found.unwrap_or_default();
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].ends_with("in a.twig at line 1.")
                && found[1].ends_with("in sub/b.twig at line 1.")
        );
        assert!(
            DeprecationCollector::new(&env)
                .collect_dir(Path::new("/nonexistent-twig-rs"), ".twig")
                .is_err()
        );
    }
}
