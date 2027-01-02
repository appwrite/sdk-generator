use super::{Autoescape, Environment, EnvironmentOptions};
use crate::error::Error;
use crate::loader::{FilesystemLoader, Loader, MAIN_NAMESPACE};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Builds an [`Environment`]; see [`Environment::builder`].
///
/// ```no_run
/// use twig_rs::Environment;
///
/// let env = Environment::builder()
///     .templates_dir("templates")
///     .namespace_dir("admin", "src/admin/views")
///     .auto_reload(true)
///     .build()?;
/// # Ok::<(), twig_rs::Error>(())
/// ```
#[derive(Default)]
pub struct EnvironmentBuilder {
    options: EnvironmentOptions,
    dirs: Vec<(String, PathBuf)>,
    root: Option<PathBuf>,
    loader: Option<Arc<dyn Loader>>,
}

impl Environment {
    /// A builder with the default options and no loader.
    pub fn builder() -> EnvironmentBuilder {
        EnvironmentBuilder::default()
    }
}

impl EnvironmentBuilder {
    /// Replaces all options at once (later option calls still apply on top).
    pub fn options(mut self, options: EnvironmentOptions) -> Self {
        self.options = options;
        self
    }

    /// Adds a template directory to the main namespace (`index.twig`). Relative paths resolve
    /// against the current directory, or against [`root`](Self::root).
    pub fn templates_dir(self, dir: impl AsRef<Path>) -> Self {
        self.namespace_dir(MAIN_NAMESPACE, dir)
    }

    /// Adds a template directory to `namespace` (`@namespace/index.twig`).
    pub fn namespace_dir(mut self, namespace: &str, dir: impl AsRef<Path>) -> Self {
        self.dirs
            .push((namespace.to_owned(), dir.as_ref().to_path_buf()));
        self
    }

    /// The directory relative template directories resolve against (default: the current one).
    pub fn root(mut self, root: impl AsRef<Path>) -> Self {
        self.root = Some(root.as_ref().to_path_buf());
        self
    }

    /// Uses `loader` instead of directories (an error to combine with directories).
    pub fn loader(mut self, loader: impl Loader + 'static) -> Self {
        self.loader = Some(Arc::new(loader));
        self
    }

    /// `debug` option.
    pub fn debug(mut self, on: bool) -> Self {
        self.options.debug = on;
        self
    }

    /// `strict_variables` option.
    pub fn strict_variables(mut self, on: bool) -> Self {
        self.options.strict_variables = on;
        self
    }

    /// `autoescape` option.
    pub fn autoescape(mut self, autoescape: Autoescape) -> Self {
        self.options.autoescape = autoescape;
        self
    }

    /// `auto_reload` option: re-parse templates whose file changed.
    pub fn auto_reload(mut self, on: bool) -> Self {
        self.options.auto_reload = on;
        self
    }

    /// `relative_template_names` option: resolve `./x` and `../x` against the includer.
    pub fn relative_template_names(mut self, on: bool) -> Self {
        self.options.relative_template_names = on;
        self
    }

    /// Creates the environment. Fails when a directory does not exist, or when both a loader
    /// and directories were given.
    pub fn build(self) -> Result<Environment, Error> {
        let mut env = Environment::with_options(self.options);
        if let Some(loader) = self.loader {
            if !self.dirs.is_empty() {
                return Err(Error::loader(
                    "EnvironmentBuilder: use either loader() or template directories, not both.",
                ));
            }
            env.set_loader(loader);
        } else if !self.dirs.is_empty() {
            let loader = FilesystemLoader::empty(self.root.as_deref().and_then(Path::to_str));
            for (namespace, dir) in &self.dirs {
                loader.add_path(dir, namespace)?;
            }
            env.set_loader(loader);
        }
        Ok(env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::ArrayLoader;

    #[test]
    fn options_and_loader() {
        let env = Environment::builder()
            .debug(true)
            .strict_variables(true)
            .autoescape(Autoescape::Off)
            .auto_reload(true)
            .relative_template_names(true)
            .loader(ArrayLoader::with_templates([("a", "{{ 1 + 1 }}")]))
            .build()
            .expect("builds");
        let o = env.options();
        assert!(o.debug && o.strict_variables && o.auto_reload && o.relative_template_names);
        assert_eq!(o.autoescape, Autoescape::Off);
        assert_eq!(
            env.render("a", crate::Array::new()).ok().as_deref(),
            Some("2")
        );
    }

    #[test]
    fn missing_directory_and_conflicts_are_errors() {
        assert!(
            Environment::builder()
                .templates_dir("/no/such/dir")
                .build()
                .is_err()
        );
        let both = Environment::builder()
            .templates_dir(".")
            .loader(ArrayLoader::new())
            .build();
        assert!(both.is_err());
    }

    #[test]
    fn directories_with_namespaces() {
        let dir = std::env::temp_dir().join(format!("twig-builder-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("main")).expect("mkdir");
        std::fs::create_dir_all(dir.join("adm")).expect("mkdir");
        std::fs::write(dir.join("main/i.twig"), "main").expect("w");
        std::fs::write(dir.join("adm/i.twig"), "admin").expect("w");
        let env = Environment::builder()
            .root(&dir)
            .templates_dir("main")
            .namespace_dir("admin", "adm")
            .build()
            .expect("builds");
        let ctx = crate::Array::new();
        assert_eq!(env.render("i.twig", &ctx).ok().as_deref(), Some("main"));
        assert_eq!(
            env.render("@admin/i.twig", &ctx).ok().as_deref(),
            Some("admin")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
