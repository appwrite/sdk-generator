use super::Loader;
use crate::error::Error;
use crate::source::Source;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

const MAX_CACHE_ENTRIES: usize = 4_096;

/// `Twig\Loader\ChainLoader`: asks its loaders in order; the first one that has the template
/// wins.
#[derive(Default)]
pub struct ChainLoader {
    loaders: RwLock<Vec<Arc<dyn Loader>>>,
    exists_cache: Mutex<HashMap<String, bool>>,
    /// `exists` neither reads nor fills `exists_cache` (`set_lookup_cache(false)`).
    uncached: AtomicBool,
}

impl ChainLoader {
    /// An empty chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// A chain of already shared loaders.
    pub fn with_loaders(loaders: impl IntoIterator<Item = Arc<dyn Loader>>) -> Self {
        let chain = Self::new();
        for l in loaders {
            chain.add_shared(l);
        }
        chain
    }

    /// Appends `loader`.
    pub fn add_loader(&self, loader: impl Loader + 'static) {
        self.add_shared(Arc::new(loader));
    }

    /// Appends a loader that is also held elsewhere.
    pub fn add_shared(&self, loader: Arc<dyn Loader>) {
        if let Ok(mut l) = self.loaders.write() {
            l.push(loader);
        }
        self.forget();
    }

    /// Forgets which names exist and clears the caches of the loaders in the chain.
    ///
    /// The answers do not expire: without this call a name that no loader had stays unknown
    /// while the chain lives. With `auto_reload` the environment calls it for you.
    pub fn clear_cache(&self) {
        self.forget();
        for loader in self.loaders() {
            loader.clear_cache();
        }
    }

    /// Turns the chain's own memory of which names exist on (the default) or off. The loaders
    /// in the chain keep their own setting.
    pub fn set_lookup_cache(&self, enabled: bool) {
        self.uncached.store(!enabled, Ordering::Relaxed);
        self.forget();
    }

    /// Whether `exists` answers are cached (see [`set_lookup_cache`](Self::set_lookup_cache)).
    pub fn lookup_cache(&self) -> bool {
        !self.uncached.load(Ordering::Relaxed)
    }

    fn forget(&self) {
        if let Ok(mut c) = self.exists_cache.lock() {
            c.clear();
        }
    }

    /// The loaders, in lookup order.
    pub fn loaders(&self) -> Vec<Arc<dyn Loader>> {
        self.loaders.read().map(|l| l.clone()).unwrap_or_default()
    }

    fn not_defined(name: &str, exceptions: &[String]) -> Error {
        let detail = if exceptions.is_empty() {
            String::new()
        } else {
            format!(" ({})", exceptions.join(", "))
        };
        Error::loader(format!("Template \"{name}\" is not defined{detail}."))
    }
}

impl Loader for ChainLoader {
    fn source(&self, name: &str) -> Result<Source, Error> {
        let mut exceptions = Vec::new();
        for loader in self.loaders() {
            if !loader.exists(name) {
                continue;
            }
            match loader.source(name) {
                Ok(s) => return Ok(s),
                Err(e) => exceptions.push(e.to_string()),
            }
        }
        Err(Self::not_defined(name, &exceptions))
    }

    fn exists(&self, name: &str) -> bool {
        if !self.lookup_cache() {
            return self.loaders().iter().any(|l| l.exists(name));
        }
        if let Some(known) = self
            .exists_cache
            .lock()
            .ok()
            .and_then(|c| c.get(name).copied())
        {
            return known;
        }
        let found = self.loaders().iter().any(|l| l.exists(name));
        if let Ok(mut c) = self.exists_cache.lock() {
            // A full cache starts over, so names that become hot later are cached again.
            if c.len() >= MAX_CACHE_ENTRIES && !c.contains_key(name) {
                c.clear();
            }
            c.insert(name.to_owned(), found);
        }
        found
    }

    fn cache_key(&self, name: &str) -> Result<String, Error> {
        let mut exceptions = Vec::new();
        for loader in self.loaders() {
            if !loader.exists(name) {
                continue;
            }
            match loader.cache_key(name) {
                Ok(k) => return Ok(k),
                Err(e) => exceptions.push(format!("{}: {e}", loader.class_name())),
            }
        }
        Err(Self::not_defined(name, &exceptions))
    }

    fn is_fresh(&self, name: &str, time: i64) -> Result<bool, Error> {
        let mut exceptions = Vec::new();
        for loader in self.loaders() {
            if !loader.exists(name) {
                continue;
            }
            match loader.is_fresh(name, time) {
                Ok(f) => return Ok(f),
                Err(e) => exceptions.push(format!("{}: {e}", loader.class_name())),
            }
        }
        Err(Self::not_defined(name, &exceptions))
    }

    fn clear_cache(&self) {
        ChainLoader::clear_cache(self);
    }

    fn class_name(&self) -> String {
        "Twig\\Loader\\ChainLoader".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::loader::ArrayLoader;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn arr(items: &[(&str, &str)]) -> ArrayLoader {
        ArrayLoader::with_templates(items.iter().copied())
    }

    #[test]
    fn first_loader_with_the_template_wins() {
        let c = ChainLoader::new();
        c.add_loader(arr(&[("foo", "bar")]));
        c.add_loader(arr(&[("errors/index.html", "baz"), ("foo", "no")]));
        assert_eq!(
            c.source("foo").map(|s| s.code().to_owned()).ok().as_deref(),
            Some("bar")
        );
        let s = c.source("errors/index.html").expect("found");
        assert_eq!(
            (s.name(), s.path(), s.code()),
            ("errors/index.html", "", "baz")
        );
    }

    #[test]
    fn missing_templates_and_empty_chain() {
        let c = ChainLoader::new();
        let e = c.source("foo").err().map(|e| e.to_string());
        assert_eq!(e.as_deref(), Some("Template \"foo\" is not defined."));
        assert!(c.cache_key("foo").is_err() && c.is_fresh("foo", 0).is_err() && !c.exists("foo"));
    }

    #[test]
    fn cache_key_and_freshness_follow_the_first_match() {
        let c = ChainLoader::with_loaders([
            Arc::new(arr(&[("foo", "bar")])) as Arc<dyn Loader>,
            Arc::new(arr(&[("foo", "foobar"), ("bar", "foo")])),
        ]);
        assert_eq!(c.cache_key("foo").ok().as_deref(), Some("foo:bar"));
        assert_eq!(c.cache_key("bar").ok().as_deref(), Some("bar:foo"));
        assert_eq!(c.is_fresh("bar", 0).ok(), Some(true));
        assert_eq!(c.class_name(), "Twig\\Loader\\ChainLoader");
    }

    #[test]
    fn add_loader_keeps_order() {
        let foo: Arc<dyn Loader> = Arc::new(arr(&[("foo", "foo:code")]));
        let c = ChainLoader::with_loaders([foo.clone()]);
        c.add_loader(arr(&[("bar", "bar:code")]));
        c.add_shared(Arc::new(arr(&[("baz", "baz:code")])));
        for (n, code) in [
            ("foo", "foo:code"),
            ("bar", "bar:code"),
            ("baz", "baz:code"),
        ] {
            assert_eq!(
                c.source(n).map(|s| s.code().to_owned()).ok().as_deref(),
                Some(code)
            );
        }
        let loaders = c.loaders();
        assert_eq!(loaders.len(), 3);
        assert!(Arc::ptr_eq(&loaders[0], &foo));
    }

    /// A loader that counts `exists()` calls and breaks every other method.
    struct Probe(Arc<AtomicUsize>, bool);

    impl Loader for Probe {
        fn source(&self, _: &str) -> Result<Source, Error> {
            Err(Error::loader("source must not be called"))
        }
        fn exists(&self, _: &str) -> bool {
            self.0.fetch_add(1, Ordering::SeqCst);
            self.1
        }
        fn cache_key(&self, _: &str) -> Result<String, Error> {
            Err(Error::loader("no key"))
        }
        fn is_fresh(&self, _: &str, _: i64) -> Result<bool, Error> {
            Err(Error::loader("no freshness"))
        }
        fn class_name(&self) -> String {
            "Probe".into()
        }
    }

    #[test]
    fn exists_asks_each_loader_once_and_caches() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = ChainLoader::new();
        c.add_loader(Probe(calls.clone(), false));
        c.add_loader(Probe(calls.clone(), true));
        assert!(c.exists("foo") && c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        c.add_loader(arr(&[]));
        assert!(c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn loader_failures_are_collected() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = ChainLoader::new();
        c.add_loader(Probe(calls, true));
        let e = c.source("x").err().map(|e| e.to_string());
        assert_eq!(
            e.as_deref(),
            Some("Template \"x\" is not defined (source must not be called).")
        );
        let e = c.cache_key("x").err().map(|e| e.to_string());
        assert_eq!(
            e.as_deref(),
            Some("Template \"x\" is not defined (Probe: no key).")
        );
        let e = c.is_fresh("x", 0).err().map(|e| e.to_string());
        assert_eq!(
            e.as_deref(),
            Some("Template \"x\" is not defined (Probe: no freshness).")
        );
    }

    #[test]
    fn exists_cache_stays_bounded_and_keeps_caching_when_full() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = ChainLoader::new();
        c.add_loader(Probe(calls.clone(), false));
        for index in 0..MAX_CACHE_ENTRIES + 1_000 {
            assert!(!c.exists(&format!("missing-{index}")));
        }
        let entries = c.exists_cache.lock().expect("cache lock").len();
        assert!(entries <= MAX_CACHE_ENTRIES, "cached {entries} names");

        let before = calls.load(Ordering::SeqCst);
        assert!(!c.exists("hot") && !c.exists("hot"));
        assert_eq!(calls.load(Ordering::SeqCst), before + 1);
    }

    /// A loader that counts `clear_cache()` calls and has no templates.
    struct Cleared(Arc<AtomicUsize>);

    impl Loader for Cleared {
        fn source(&self, _: &str) -> Result<Source, Error> {
            Err(Error::loader("none"))
        }
        fn exists(&self, _: &str) -> bool {
            false
        }
        fn clear_cache(&self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn clear_cache_asks_again_and_reaches_the_loaders() {
        let calls = Arc::new(AtomicUsize::new(0));
        let cleared = Arc::new(AtomicUsize::new(0));
        let c = ChainLoader::new();
        c.add_loader(Probe(calls.clone(), false));
        c.add_loader(Cleared(cleared.clone()));
        assert!(!c.exists("foo") && !c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        c.clear_cache();
        assert_eq!(cleared.load(Ordering::SeqCst), 1);
        assert!(!c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        // Through the trait, as the environment calls it.
        let shared: Arc<dyn Loader> = Arc::new(c);
        shared.clear_cache();
        assert_eq!(cleared.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn without_the_lookup_cache_every_exists_asks_the_loaders() {
        let calls = Arc::new(AtomicUsize::new(0));
        let c = ChainLoader::new();
        c.add_loader(Probe(calls.clone(), false));
        assert!(c.lookup_cache());
        c.set_lookup_cache(false);
        assert!(!c.lookup_cache());
        assert!(!c.exists("foo") && !c.exists("foo") && !c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
        assert!(c.exists_cache.lock().expect("cache lock").is_empty());
        c.set_lookup_cache(true);
        assert!(!c.exists("foo") && !c.exists("foo"));
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }
}
