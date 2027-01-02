//! Templates next to the code (feature `embed`): [`templates!`](crate::templates),
//! [`embed_templates!`](crate::embed_templates) and [`template!`](crate::template).
//!
//! `templates!("templates")` reads from disk in debug builds and embeds every `*.twig` file in
//! release builds; both give a [`TemplateDir`] with the same names. See `docs/embedding.md`.

mod macros;

pub use crate::loader::{EmbeddedLoader, EmbeddedTemplate};
pub use twig_embed::embed_dir;

use crate::error::Error;
use crate::loader::{FilesystemLoader, Loader};
use crate::source::Source;

/// The loader `templates!` returns: the directory on disk (debug builds) or the embedded
/// copy (release builds).
pub enum TemplateDir {
    /// Read from the directory on every load; changed files are picked up without a rebuild.
    Disk(FilesystemLoader),
    /// Compiled into the binary.
    Embedded(EmbeddedLoader),
    /// The directory given to `templates!` does not exist; every lookup reports it.
    Missing(String),
}

impl TemplateDir {
    /// The directory `dir`, relative to `manifest_dir` (the crate root), read from disk.
    /// A missing directory is not an error here: lookups fail with a message naming it.
    pub fn disk(manifest_dir: &str, dir: &str) -> Self {
        match FilesystemLoader::new([dir], Some(manifest_dir)) {
            Ok(loader) => Self::Disk(loader),
            Err(_) => Self::Missing(format!("{manifest_dir}/{dir}")),
        }
    }

    /// The table made by `embed_dir!` (or any sorted `(name, code)` slice).
    pub fn embedded(templates: &'static [EmbeddedTemplate]) -> Self {
        Self::Embedded(EmbeddedLoader::new(templates))
    }

    /// Whether the templates are compiled in (as opposed to read from disk).
    pub fn is_embedded(&self) -> bool {
        matches!(self, Self::Embedded(_))
    }

    fn inner(&self) -> Result<&dyn Loader, Error> {
        match self {
            Self::Disk(l) => Ok(l),
            Self::Embedded(l) => Ok(l),
            Self::Missing(path) => Err(Error::loader(format!(
                "The template directory \"{path}\" does not exist."
            ))),
        }
    }
}

impl Loader for TemplateDir {
    fn source(&self, name: &str) -> Result<Source, Error> {
        self.inner()?.source(name)
    }

    fn exists(&self, name: &str) -> bool {
        self.inner().is_ok_and(|l| l.exists(name))
    }

    fn cache_key(&self, name: &str) -> Result<String, Error> {
        self.inner()?.cache_key(name)
    }

    fn is_fresh(&self, name: &str, time: i64) -> Result<bool, Error> {
        self.inner()?.is_fresh(name, time)
    }

    fn clear_cache(&self) {
        if let Ok(loader) = self.inner() {
            loader.clear_cache();
        }
    }

    fn class_name(&self) -> String {
        match self {
            Self::Disk(l) => l.class_name(),
            Self::Embedded(l) => l.class_name(),
            Self::Missing(_) => "Twig\\Loader\\FilesystemLoader".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static T: &[EmbeddedTemplate] = &[("a.twig", "A")];

    #[test]
    fn embedded_variant_delegates() {
        let d = TemplateDir::embedded(T);
        assert!(d.is_embedded());
        assert!(d.exists("a.twig"));
        assert_eq!(d.source("a.twig").unwrap().code(), "A");
        assert!(d.cache_key("a.twig").unwrap().starts_with("a.twig:"));
        assert!(d.is_fresh("a.twig", 0).unwrap());
        assert_eq!(d.class_name(), "Twig\\Loader\\EmbeddedLoader");
    }

    #[test]
    fn missing_directory_is_reported_by_every_lookup() {
        let d = TemplateDir::disk(env!("CARGO_MANIFEST_DIR"), "no-such-dir");
        assert!(!d.is_embedded());
        assert!(!d.exists("a.twig"));
        let e = d
            .source("a.twig")
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            e.contains("no-such-dir") && e.contains("does not exist"),
            "{e}"
        );
        assert!(d.cache_key("a.twig").is_err());
        assert!(d.is_fresh("a.twig", 0).is_err());
    }

    #[test]
    fn disk_variant_sees_edits_without_a_rebuild() {
        let root = std::env::temp_dir().join(format!("twig-embed-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("t/sub")).unwrap();
        std::fs::write(root.join("t/sub/a.twig"), "one").unwrap();
        let d = TemplateDir::disk(&root.to_string_lossy(), "t");
        assert_eq!(d.source("sub/a.twig").unwrap().code(), "one");
        std::fs::write(root.join("t/sub/a.twig"), "two").unwrap();
        assert_eq!(d.source("sub/a.twig").unwrap().code(), "two");
        // what auto-reload asks: unchanged since the last read is fresh, an edit is not
        assert!(d.is_fresh("sub/a.twig", 0).unwrap());
        std::fs::write(root.join("t/sub/a.twig"), "three, longer").unwrap();
        assert!(!d.is_fresh("sub/a.twig", i64::MAX).unwrap());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn disk_variant_reads_the_directory() {
        let d = TemplateDir::disk(env!("CARGO_MANIFEST_DIR"), "examples");
        assert!(matches!(d, TemplateDir::Disk(_)));
        assert!(!d.exists("nope.twig"));
        assert_eq!(d.class_name(), "Twig\\Loader\\FilesystemLoader");
    }
}
