//! `Twig\Runtime\EscaperRuntime`: the strategy table, custom escapers and safe classes.
//!
//! Strings are always UTF-8 here, so the PHP implementation's `iconv` round trips have no counterpart.

use super::{escape_css, escape_html, escape_html_attr, escape_js, escape_url};
use crate::error::Error;
use std::collections::HashMap;
use std::sync::Arc;

/// A custom escaper: `(string, charset) -> string`.
pub type EscaperFn = Arc<dyn Fn(&str, &str) -> Result<String, Error> + Send + Sync>;

/// The built-in strategies, in the order `Invalid escaping strategy` lists them.
pub const BUILTIN_STRATEGIES: [&str; 6] =
    ["html", "js", "url", "css", "html_attr", "html_attr_relaxed"];

/// `EscaperRuntime::IMPLIED_STRATEGIES`: what else a value declared safe for `declared` is safe for.
pub fn implied_strategies(declared: &str) -> &'static [&'static str] {
    match declared {
        "html_attr" => &["html_attr_relaxed", "html"],
        "html_attr_relaxed" => &["html"],
        _ => &[],
    }
}

/// Custom escapers and safe classes of an environment.
#[derive(Clone, Default)]
pub struct EscaperRuntime {
    escapers: Vec<(String, EscaperFn)>,
    safe_classes: HashMap<String, Vec<String>>,
}

impl EscaperRuntime {
    /// `setEscaper()`: defines (or replaces) the escaper of a strategy.
    pub fn set_escaper(&mut self, strategy: &str, escaper: EscaperFn) {
        match self.escapers.iter_mut().find(|(n, _)| n == strategy) {
            Some(slot) => slot.1 = escaper,
            None => self.escapers.push((strategy.to_owned(), escaper)),
        }
    }

    /// `getEscapers()`: the names of the custom escapers in definition order.
    pub fn escaper_names(&self) -> Vec<&str> {
        self.escapers.iter().map(|(n, _)| n.as_str()).collect()
    }

    /// `setSafeClasses()`.
    pub fn set_safe_classes(&mut self, classes: &[(&str, &[&str])]) {
        self.safe_classes.clear();
        for (class, strategies) in classes {
            self.add_safe_class(class, strategies);
        }
    }

    /// `addSafeClass()`: stringable objects of `class` (and its subtypes) are safe for the strategies.
    pub fn add_safe_class(&mut self, class: &str, strategies: &[&str]) {
        self.safe_classes
            .entry(class.trim_start_matches('\\').to_owned())
            .or_default()
            .extend(strategies.iter().map(|s| (*s).to_owned()));
    }

    /// Whether an object of type `class` with the given parent types and interfaces may be
    /// printed unescaped for `strategy` (`safeLookup[$strategy][$c]` or `safeLookup['all'][$c]`).
    pub fn is_safe_class(&self, class: &str, parents: &[String], strategy: &str) -> bool {
        std::iter::once(class)
            .chain(parents.iter().map(String::as_str))
            .filter_map(|c| self.safe_classes.get(c))
            .flatten()
            .any(|declared| {
                declared == "all"
                    || declared == strategy
                    || implied_strategies(declared).contains(&strategy)
            })
    }

    /// `escape()` for a non-empty string.
    pub fn escape_str(&self, plain: &str, strategy: &str, charset: &str) -> Result<String, Error> {
        Ok(match strategy {
            "html" => escape_html(plain),
            "js" => escape_js(plain),
            "css" => escape_css(plain),
            "html_attr" => escape_html_attr(plain, false),
            "html_attr_relaxed" => escape_html_attr(plain, true),
            "url" => escape_url(plain),
            other => {
                if let Some((_, f)) = self.escapers.iter().find(|(n, _)| n == other) {
                    return f(plain, charset);
                }
                let mut valid: Vec<&str> = BUILTIN_STRATEGIES.to_vec();
                valid.extend(self.escaper_names());
                return Err(Error::runtime(format!(
                    "Invalid escaping strategy \"{other}\" (valid ones: \"{}\").",
                    valid.join("\", \"")
                )));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upper() -> EscaperFn {
        Arc::new(|s, charset| Ok(format!("{}@{charset}", s.to_uppercase())))
    }

    #[test]
    fn builtin_strategies_dispatch() {
        let r = EscaperRuntime::default();
        assert_eq!(
            r.escape_str("<&>", "html", "UTF-8").unwrap_or_default(),
            "&lt;&amp;&gt;"
        );
        assert_eq!(
            r.escape_str("<", "js", "UTF-8").unwrap_or_default(),
            "\\u003C"
        );
        assert_eq!(
            r.escape_str("<", "css", "UTF-8").unwrap_or_default(),
            "\\3C "
        );
        assert_eq!(r.escape_str("<", "url", "UTF-8").unwrap_or_default(), "%3C");
        assert_eq!(
            r.escape_str("<", "html_attr", "UTF-8").unwrap_or_default(),
            "&lt;"
        );
        assert_eq!(
            r.escape_str(":", "html_attr_relaxed", "UTF-8")
                .unwrap_or_default(),
            ":"
        );
    }

    #[test]
    fn custom_escapers_and_error_message() {
        let mut r = EscaperRuntime::default();
        r.set_escaper("up", upper());
        assert_eq!(
            r.escape_str("ab", "up", "ISO-8859-1").unwrap_or_default(),
            "AB@ISO-8859-1"
        );
        r.set_escaper("up", Arc::new(|_, _| Ok("x".into())));
        assert_eq!(r.escape_str("ab", "up", "UTF-8").unwrap_or_default(), "x");
        assert_eq!(r.escaper_names(), ["up"]);
        let e = r
            .escape_str("a", "nope", "UTF-8")
            .err()
            .map(|e| e.raw_message().to_owned());
        assert_eq!(
            e.as_deref(),
            Some(
                "Invalid escaping strategy \"nope\" (valid ones: \"html\", \"js\", \"url\", \"css\", \"html_attr\", \"html_attr_relaxed\", \"up\")."
            )
        );
    }

    #[test]
    fn custom_escaper_errors_propagate() {
        let mut r = EscaperRuntime::default();
        r.set_escaper("bad", Arc::new(|_, _| Err(Error::runtime("boom"))));
        assert!(r.escape_str("a", "bad", "UTF-8").is_err());
    }

    #[test]
    fn implied_strategies_table() {
        assert_eq!(
            implied_strategies("html_attr"),
            ["html_attr_relaxed", "html"]
        );
        assert_eq!(implied_strategies("html_attr_relaxed"), ["html"]);
        assert!(implied_strategies("html").is_empty());
    }

    #[test]
    fn safe_classes_follow_parents_and_implied_strategies() {
        let mut r = EscaperRuntime::default();
        r.set_safe_classes(&[("\\Base", &["html_attr"]), ("Other", &["all"])]);
        r.add_safe_class("Base", &["js"]);
        let parents = vec!["Base".to_owned()];
        assert!(r.is_safe_class("Child", &parents, "html_attr"));
        assert!(r.is_safe_class("Child", &parents, "html"));
        assert!(r.is_safe_class("Child", &parents, "html_attr_relaxed"));
        assert!(r.is_safe_class("Child", &parents, "js"));
        assert!(!r.is_safe_class("Child", &parents, "css"));
        assert!(!r.is_safe_class("Child", &[], "html"));
        assert!(r.is_safe_class("Other", &[], "css"));
        r.set_safe_classes(&[]);
        assert!(!r.is_safe_class("Other", &[], "css"));
    }
}
