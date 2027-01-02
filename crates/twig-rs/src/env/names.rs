//! Includer-relative template names (opt-in, `EnvironmentOptions::relative_template_names`).
//!
//! Off by default because `./x.twig` is a valid root-relative name in PHP Twig. The resolved
//! name is canonical: it is the cache key and what the loader sees.

use super::Environment;
use crate::error::Error;
use std::borrow::Cow;

/// Whether `name` is an includer-relative name (`./...` or `../...`).
pub fn is_relative_name(name: &str) -> bool {
    name.starts_with("./") || name.starts_with("../")
}

/// Resolves `requested` against the directory of `parent`.
///
/// Returns `Ok(None)` when `requested` is not relative. A `@namespace/` prefix of the parent is
/// kept, and `..` can never climb above the root of the (namespaced) template tree.
pub fn resolve_relative(parent: &str, requested: &str) -> Result<Option<String>, Error> {
    if !is_relative_name(requested) {
        return Ok(None);
    }
    let parent = parent.replace('\\', "/");
    let (prefix, path) = match parent.strip_prefix('@').and_then(|_| parent.find('/')) {
        Some(pos) => (&parent[..=pos], &parent[pos + 1..]),
        None => ("", parent.as_str()),
    };
    let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
    let mut parts: Vec<String> = dir
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .map(str::to_owned)
        .collect();
    for part in requested.replace('\\', "/").split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(Error::loader(format!(
                        "Template \"{requested}\" requested from \"{parent}\" climbs above the template root."
                    )));
                }
            }
            other => parts.push(other.to_owned()),
        }
    }
    if parts.is_empty() {
        return Err(Error::loader(format!(
            "Template \"{requested}\" requested from \"{parent}\" does not name a template."
        )));
    }
    Ok(Some(format!("{prefix}{}", parts.join("/"))))
}

impl Environment {
    /// The canonical name of `requested` when it is asked for by the template `parent`.
    ///
    /// The identity unless `relative_template_names` is on and `requested` starts with `./` or `../`.
    pub fn resolve_template_name<'n>(
        &self,
        parent: &str,
        requested: &'n str,
    ) -> Result<Cow<'n, str>, Error> {
        if !self.options().relative_template_names {
            return Ok(Cow::Borrowed(requested));
        }
        Ok(match resolve_relative(parent, requested)? {
            Some(name) => Cow::Owned(name),
            None => Cow::Borrowed(requested),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(parent: &str, requested: &str) -> Option<String> {
        resolve_relative(parent, requested).ok().flatten()
    }

    #[test]
    fn resolves_against_the_parent_directory() {
        assert_eq!(
            r("pages/home.twig", "./partials/card.twig").as_deref(),
            Some("pages/partials/card.twig")
        );
        assert_eq!(
            r("pages/home.twig", "../layout.twig").as_deref(),
            Some("layout.twig")
        );
        assert_eq!(r("a/b/c.twig", "../../x.twig").as_deref(), Some("x.twig"));
        assert_eq!(r("home.twig", "./x.twig").as_deref(), Some("x.twig"));
        assert_eq!(r("a/b.twig", "./c/../d.twig").as_deref(), Some("a/d.twig"));
        assert_eq!(r("a\\b.twig", "./c.twig").as_deref(), Some("a/c.twig"));
    }

    #[test]
    fn other_names_are_untouched() {
        assert_eq!(r("a/b.twig", "x.twig"), None);
        assert_eq!(r("a/b.twig", "@ns/x.twig"), None);
        assert_eq!(r("a/b.twig", ".hidden.twig"), None);
        assert_eq!(r("a/b.twig", "/abs.twig"), None);
    }

    #[test]
    fn keeps_the_namespace() {
        assert_eq!(
            r("@ns/pages/a.twig", "./b.twig").as_deref(),
            Some("@ns/pages/b.twig")
        );
        assert_eq!(
            r("@ns/pages/a.twig", "../b.twig").as_deref(),
            Some("@ns/b.twig")
        );
        let e = resolve_relative("@ns/a.twig", "../b.twig")
            .err()
            .map(|e| e.to_string());
        assert!(e.is_some_and(|m| m.contains("climbs above")));
    }

    #[test]
    fn climbing_is_an_error() {
        for (parent, req) in [("a.twig", "../x.twig"), ("a/b.twig", "../../x.twig")] {
            let e = resolve_relative(parent, req).err().map(|e| e.to_string());
            let msg = e.unwrap_or_default();
            assert!(
                msg.contains(req) && msg.contains(parent) && msg.contains("climbs above"),
                "{msg}"
            );
        }
        assert!(resolve_relative("a/b.twig", "./..").is_err());
    }

    #[test]
    fn option_off_is_the_identity() {
        let env = Environment::new();
        assert_eq!(
            env.resolve_template_name("a/b.twig", "./x").ok().as_deref(),
            Some("./x")
        );
        assert_eq!(
            env.resolve_template_name("a/b.twig", "../../x")
                .ok()
                .as_deref(),
            Some("../../x")
        );
    }
}
