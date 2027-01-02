use super::Loader;
use crate::error::Error;
use crate::source::Source;
use std::collections::HashMap;
use std::sync::RwLock;

/// `Twig\Loader\ArrayLoader`: templates held in memory.
#[derive(Default)]
pub struct ArrayLoader {
    templates: RwLock<HashMap<String, String>>,
}

impl ArrayLoader {
    /// An empty loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// A loader holding the given `(name, code)` templates.
    pub fn with_templates<K: Into<String>, V: Into<String>>(
        templates: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        let loader = Self::new();
        for (name, code) in templates {
            loader.set_template(name, code);
        }
        loader
    }

    /// Adds or replaces a template (`setTemplate()`).
    pub fn set_template(&self, name: impl Into<String>, code: impl Into<String>) {
        if let Ok(mut t) = self.templates.write() {
            t.insert(name.into(), code.into());
        }
    }
}

impl Loader for ArrayLoader {
    fn source(&self, name: &str) -> Result<Source, Error> {
        let code = self
            .templates
            .read()
            .ok()
            .and_then(|t| t.get(name).cloned());
        match code {
            Some(code) => Ok(Source::new(code, name)),
            None => Err(Error::loader(format!(
                "Template \"{name}\" is not defined."
            ))),
        }
    }

    fn exists(&self, name: &str) -> bool {
        self.templates.read().is_ok_and(|t| t.contains_key(name))
    }

    fn cache_key(&self, name: &str) -> Result<String, Error> {
        // `name:code`: the name prefix keeps equal bodies of different templates apart
        Ok(format!("{name}:{}", self.source(name)?.code()))
    }

    fn is_fresh(&self, name: &str, _time: i64) -> Result<bool, Error> {
        self.source(name).map(|_| true)
    }

    fn class_name(&self) -> String {
        "Twig\\Loader\\ArrayLoader".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_reports_missing() {
        let l = ArrayLoader::with_templates([("a", "A")]);
        assert_eq!(
            l.source("a").map(|s| s.code().to_owned()).ok().as_deref(),
            Some("A")
        );
        assert!(l.exists("a") && !l.exists("b"));
        let e = l.source("b").err().map(|e| e.to_string());
        assert_eq!(e.as_deref(), Some("Template \"b\" is not defined."));
        l.set_template("b", "B");
        assert!(l.exists("b"));
    }

    #[test]
    fn cache_key_is_name_and_code() {
        let l = ArrayLoader::with_templates([("foo", "bar"), ("baz", "bar"), ("foo__", "bar2")]);
        assert_eq!(l.cache_key("foo").ok().as_deref(), Some("foo:bar"));
        assert_eq!(l.cache_key("baz").ok().as_deref(), Some("baz:bar"));
        assert_eq!(l.cache_key("foo__").ok().as_deref(), Some("foo__:bar2"));
        assert!(l.cache_key("none").is_err());
    }

    #[test]
    fn freshness() {
        let l = ArrayLoader::with_templates([("foo", "bar")]);
        assert_eq!(l.is_fresh("foo", 0).ok(), Some(true));
        let e = l.is_fresh("none", 0).err().map(|e| e.to_string());
        assert_eq!(e.as_deref(), Some("Template \"none\" is not defined."));
        assert_eq!(l.class_name(), "Twig\\Loader\\ArrayLoader");
    }
}
