//! Template loaders (`Twig\Loader\*`): a [`Loader`] turns a template name into a [`Source`].
//! Built in: [`ArrayLoader`], [`FilesystemLoader`], [`ChainLoader`], [`EmbeddedLoader`],
//! and [`BytesLoader`] (which decodes byte templates through the registered charset codec).

mod array;
mod bytes;
mod chain;

mod embedded;
mod filesystem;

pub use array::ArrayLoader;
pub use bytes::BytesLoader;
pub use chain::ChainLoader;
pub use embedded::{EmbeddedLoader, EmbeddedTemplate};
pub use filesystem::{FilesystemLoader, MAIN_NAMESPACE};

use crate::error::Error;
use crate::source::Source;
use crate::sync::MaybeSendSync;
use std::sync::Arc;

/// Finds template sources by name (`Twig\Loader\LoaderInterface`).
pub trait Loader: MaybeSendSync {
    /// The source of `name`; a `LoaderError` when it does not exist.
    fn source(&self, name: &str) -> Result<Source, Error>;

    /// Whether `name` exists.
    fn exists(&self, name: &str) -> bool;

    /// The cache key of `name` (`getCacheKey()`): changes whenever the template might.
    /// The default is `name:code`, which is what [`ArrayLoader`] uses.
    fn cache_key(&self, name: &str) -> Result<String, Error> {
        Ok(format!("{name}:{}", self.source(name)?.code()))
    }

    /// Whether the compiled form of `name` is still current for a cache written at `time`
    /// (seconds since the Unix epoch). The default is `true` for templates that exist.
    fn is_fresh(&self, name: &str, _time: i64) -> Result<bool, Error> {
        self.source(name).map(|_| true)
    }

    /// Forgets what the loader remembered about earlier lookups (paths it found, lookups that
    /// failed, existence answers), so the next lookup looks again. The default does nothing,
    /// which is right for a loader without such a memory.
    ///
    /// The lookup caches of [`FilesystemLoader`] and [`ChainLoader`] do not expire on their
    /// own: a template that was missing once stays missing while the loader lives. With
    /// `auto_reload` the environment calls this when a render starts and when a template is
    /// loaded or tested by name; without it, call it after adding, removing or moving templates.
    fn clear_cache(&self) {}

    /// The PHP class name this loader corresponds to, used in [`ChainLoader`] error messages.
    fn class_name(&self) -> String {
        "Twig\\Loader\\LoaderInterface".to_owned()
    }
}

impl<L: Loader + ?Sized> Loader for Arc<L> {
    fn source(&self, name: &str) -> Result<Source, Error> {
        (**self).source(name)
    }

    fn exists(&self, name: &str) -> bool {
        (**self).exists(name)
    }

    fn cache_key(&self, name: &str) -> Result<String, Error> {
        (**self).cache_key(name)
    }

    fn is_fresh(&self, name: &str, time: i64) -> Result<bool, Error> {
        (**self).is_fresh(name, time)
    }

    fn clear_cache(&self) {
        (**self).clear_cache();
    }

    fn class_name(&self) -> String {
        (**self).class_name()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only `source` and `exists`: everything else comes from the trait defaults.
    struct Minimal;

    impl Loader for Minimal {
        fn source(&self, name: &str) -> Result<Source, Error> {
            if name == "a" {
                Ok(Source::new("code", name))
            } else {
                Err(Error::loader("nope"))
            }
        }

        fn exists(&self, name: &str) -> bool {
            name == "a"
        }
    }

    #[test]
    fn trait_defaults() {
        let l = Minimal;
        assert_eq!(l.cache_key("a").ok().as_deref(), Some("a:code"));
        assert!(l.cache_key("b").is_err());
        assert_eq!(l.is_fresh("a", 0).ok(), Some(true));
        assert!(l.is_fresh("b", 0).is_err());
        assert_eq!(l.class_name(), "Twig\\Loader\\LoaderInterface");
    }

    #[test]
    fn shared_loaders_delegate() {
        let shared: Arc<dyn Loader> = Arc::new(ArrayLoader::with_templates([("a", "x")]));
        assert!(shared.exists("a") && !shared.exists("b"));
        assert_eq!(
            shared
                .source("a")
                .map(|s| s.code().to_owned())
                .ok()
                .as_deref(),
            Some("x")
        );
        assert_eq!(shared.cache_key("a").ok().as_deref(), Some("a:x"));
        assert_eq!(shared.is_fresh("a", 0).ok(), Some(true));
        assert_eq!(shared.class_name(), "Twig\\Loader\\ArrayLoader");
    }
}
