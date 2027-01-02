use super::Loader;
use crate::error::Error;
use crate::hash::xxh3::xxh3_64;
use crate::source::Source;

/// One embedded template: `(name, code)`.
pub type EmbeddedTemplate = (&'static str, &'static str);

/// Templates compiled into the binary: a static `(name, code)` table.
///
/// Lookups binary-search by name, so the table should be sorted (`templates!` and `embed!` do
/// this); an unsorted table is searched linearly. Names are normalised like `FilesystemLoader`
/// does, except that `@namespace/` prefixes are part of the name.
///
/// ```
/// use twig_rs::loader::EmbeddedLoader;
/// use twig_rs::{Array, Environment};
///
/// static TEMPLATES: &[(&str, &str)] = &[
///     ("base.twig", "<h1>{% block t %}{% endblock %}</h1>"),
///     ("page.twig", "{% extends 'base.twig' %}{% block t %}Hi {{ who }}{% endblock %}"),
/// ];
/// let mut env = Environment::new();
/// env.set_loader(EmbeddedLoader::new(TEMPLATES));
/// let mut ctx = Array::new();
/// ctx.insert_str("who", twig_rs::Value::str("you"));
/// assert_eq!(env.render("page.twig", &ctx).unwrap(), "<h1>Hi you</h1>");
/// ```
#[derive(Clone, Copy)]
pub struct EmbeddedLoader {
    templates: &'static [EmbeddedTemplate],
    sorted: bool,
}

impl EmbeddedLoader {
    /// A loader over `templates`, ideally sorted by name (binary search).
    pub fn new(templates: &'static [EmbeddedTemplate]) -> Self {
        let sorted = templates.windows(2).all(|w| w[0].0 < w[1].0);
        Self { templates, sorted }
    }

    /// The template names, in table order.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.templates.iter().map(|(name, _)| *name)
    }

    /// The number of templates.
    pub fn len(&self) -> usize {
        self.templates.len()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    fn lookup(&self, name: &str) -> Option<&'static EmbeddedTemplate> {
        let exact = self.find(name);
        if exact.is_some() || is_canonical(name) {
            return exact;
        }
        self.find(&normalize(name))
    }

    fn find(&self, name: &str) -> Option<&'static EmbeddedTemplate> {
        if self.sorted {
            let i = self
                .templates
                .binary_search_by(|(n, _)| (*n).cmp(name))
                .ok()?;
            self.templates.get(i)
        } else {
            self.templates.iter().find(|(n, _)| *n == name)
        }
    }

    fn missing(name: &str) -> Error {
        Error::loader(format!("Unable to find template \"{name}\"."))
    }
}

/// No `\`, no empty/`.`/`..` segment: the name is already in the form the table uses.
fn is_canonical(name: &str) -> bool {
    !name.contains('\\')
        && !name.starts_with('/')
        && !name.contains("//")
        && !name.split('/').any(|s| s == "." || s == "..")
}

fn normalize(name: &str) -> String {
    let unified = name.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in unified.split('/') {
        if part == ".." && parts.last().is_some_and(|last| *last != "..") {
            parts.pop();
        } else if !part.is_empty() && part != "." {
            parts.push(part);
        }
    }
    parts.join("/")
}

impl Loader for EmbeddedLoader {
    fn source(&self, name: &str) -> Result<Source, Error> {
        match self.lookup(name) {
            Some((n, code)) => Ok(Source::from_static(code, n)),
            None => Err(Self::missing(name)),
        }
    }

    fn exists(&self, name: &str) -> bool {
        self.lookup(name).is_some()
    }

    /// `name:` plus the XXH3 hash of the code: stable for a binary, and it changes whenever
    /// the embedded text does (a persistent compiled cache from an older build is not reused).
    fn cache_key(&self, name: &str) -> Result<String, Error> {
        match self.lookup(name) {
            Some((n, code)) => Ok(format!("{n}:{:016x}", xxh3_64(code.as_bytes()))),
            None => Err(Self::missing(name)),
        }
    }

    /// Embedded templates never change: fresh whenever they exist.
    fn is_fresh(&self, name: &str, _time: i64) -> Result<bool, Error> {
        if self.exists(name) {
            Ok(true)
        } else {
            Err(Self::missing(name))
        }
    }

    fn class_name(&self) -> String {
        "Twig\\Loader\\EmbeddedLoader".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static SORTED: &[EmbeddedTemplate] = &[
        ("a.twig", "A"),
        ("layouts/base.twig", "BASE"),
        ("z.twig", "Z"),
    ];
    static UNSORTED: &[EmbeddedTemplate] = &[("z.twig", "Z"), ("a.twig", "A")];

    #[test]
    fn finds_by_exact_name() {
        let l = EmbeddedLoader::new(SORTED);
        assert!(l.sorted);
        assert_eq!(l.source("layouts/base.twig").unwrap().code(), "BASE");
        assert_eq!(l.source("a.twig").unwrap().name(), "a.twig");
        assert!(l.exists("z.twig"));
        assert!(!l.exists("b.twig"));
        assert_eq!((l.len(), l.is_empty()), (3, false));
        assert_eq!(
            l.names().collect::<Vec<_>>(),
            ["a.twig", "layouts/base.twig", "z.twig"]
        );
    }

    #[test]
    fn source_borrows_the_static_text() {
        let l = EmbeddedLoader::new(SORTED);
        let s = l.source("a.twig").unwrap();
        assert!(std::ptr::eq(s.code().as_ptr(), SORTED[0].1.as_ptr()));
        assert_eq!(s.path(), "");
    }

    #[test]
    fn normalises_names_like_the_filesystem_loader() {
        let l = EmbeddedLoader::new(SORTED);
        for name in [
            "layouts\\base.twig",
            "./layouts/base.twig",
            "/layouts/base.twig",
            "layouts//base.twig",
            "x/../layouts/base.twig",
        ] {
            assert_eq!(l.source(name).unwrap().code(), "BASE", "{name}");
        }
        assert!(!l.exists("../a.twig"));
        // the source reports the canonical name
        assert_eq!(
            l.source("layouts\\base.twig").unwrap().name(),
            "layouts/base.twig"
        );
    }

    #[test]
    fn unsorted_tables_fall_back_to_a_linear_scan() {
        let l = EmbeddedLoader::new(UNSORTED);
        assert!(!l.sorted);
        assert_eq!(l.source("a.twig").unwrap().code(), "A");
        assert_eq!(l.source("z.twig").unwrap().code(), "Z");
        assert!(EmbeddedLoader::new(&[]).is_empty());
    }

    #[test]
    fn errors_name_the_template() {
        let l = EmbeddedLoader::new(SORTED);
        let e = l.source("nope.twig").err().map(|e| e.to_string());
        assert_eq!(e.as_deref(), Some("Unable to find template \"nope.twig\"."));
        assert!(l.cache_key("nope.twig").is_err());
        assert!(l.is_fresh("nope.twig", 0).is_err());
    }

    #[test]
    fn cache_key_and_freshness() {
        let l = EmbeddedLoader::new(SORTED);
        let k = l.cache_key("a.twig").unwrap();
        assert!(k.starts_with("a.twig:"), "{k}");
        assert_ne!(k, l.cache_key("z.twig").unwrap());
        assert_eq!(k, l.cache_key("./a.twig").unwrap());
        assert!(l.is_fresh("a.twig", 0).unwrap());
        assert_eq!(l.class_name(), "Twig\\Loader\\EmbeddedLoader");
    }
}
