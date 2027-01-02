//! Configurable URL destination policy shared by link-producing extensions.
//!
//! The default policy permits relative destinations and the `http`, `https`, `mailto` and `tel`
//! schemes. Adding `javascript`, `vbscript` or `data` makes destinations using those schemes live;
//! only permit them when the application intentionally trusts the destination source.

use std::fmt;

/// A validated set of URI schemes and whether relative URLs are permitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlSchemes {
    schemes: Vec<String>,
    allow_relative: bool,
    allow_any: bool,
}

/// An invalid URI scheme supplied to [`UrlSchemes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlSchemeError {
    scheme: String,
}

impl fmt::Display for UrlSchemeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid URI scheme {:?}", self.scheme)
    }
}

impl std::error::Error for UrlSchemeError {}

impl UrlSchemes {
    /// Creates the default policy: relative URLs and `http`, `https`, `mailto` and `tel`.
    pub fn new() -> Self {
        Self {
            schemes: vec![
                String::from("http"),
                String::from("https"),
                String::from("mailto"),
                String::from("tel"),
            ],
            allow_relative: true,
            allow_any: false,
        }
    }

    /// Adds a scheme, comparing it case-insensitively.
    ///
    /// Scheme names must follow the URI grammar: an ASCII letter followed by ASCII letters,
    /// digits, `+`, `-` or `.`. Adding `javascript`, `vbscript` or `data` makes those destinations
    /// live; do so only when their source is trusted.
    pub fn allow(mut self, scheme: impl AsRef<str>) -> Result<Self, UrlSchemeError> {
        let scheme = normalize_scheme(scheme.as_ref())?;
        if !self.schemes.iter().any(|allowed| allowed == &scheme) {
            self.schemes.push(scheme);
        }
        Ok(self)
    }

    /// Removes a scheme from the policy, comparing it case-insensitively.
    pub fn deny(mut self, scheme: impl AsRef<str>) -> Result<Self, UrlSchemeError> {
        let scheme = normalize_scheme(scheme.as_ref())?;
        self.schemes.retain(|allowed| allowed != &scheme);
        Ok(self)
    }

    /// Replaces the allowed scheme set while preserving the relative-URL setting.
    pub fn only<I, S>(mut self, schemes: I) -> Result<Self, UrlSchemeError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.schemes.clear();
        for scheme in schemes {
            let scheme = normalize_scheme(scheme.as_ref())?;
            if !self.schemes.iter().any(|allowed| allowed == &scheme) {
                self.schemes.push(scheme);
            }
        }
        self.allow_any = false;
        Ok(self)
    }

    /// Sets whether destinations without a scheme are allowed.
    pub fn allow_relative(mut self, allow: bool) -> Self {
        self.allow_relative = allow;
        self
    }

    /// Disables destination filtering, permitting every URL.
    ///
    /// This also permits active schemes such as `javascript:`, `vbscript:` and `data:`. Use only
    /// for destinations that the application fully trusts.
    pub fn allow_any(mut self) -> Self {
        self.allow_any = true;
        self
    }

    /// Returns whether `url` is allowed by this policy.
    ///
    /// Leading whitespace and control characters are ignored for classification. A colon before
    /// the first `/`, `?` or `#` makes the preceding text a scheme, regardless of its contents;
    /// this prevents browser-normalized forms such as `java\tscript:` from passing as relative.
    pub fn is_allowed(&self, url: &str) -> bool {
        if self.allow_any {
            return true;
        }
        let url = url.trim_start_matches(|character: char| {
            character.is_control() || character.is_whitespace()
        });
        let head = url.split(['/', '?', '#']).next().unwrap_or(url);
        let Some((scheme, _)) = head.split_once(':') else {
            return self.allow_relative;
        };
        self.schemes
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
    }

    pub(crate) fn allowed_schemes(&self) -> &[String] {
        &self.schemes
    }

    pub(crate) fn allows_relative(&self) -> bool {
        self.allow_relative
    }

    pub(crate) fn allows_any(&self) -> bool {
        self.allow_any
    }
}

impl Default for UrlSchemes {
    fn default() -> Self {
        Self::new()
    }
}

fn normalize_scheme(scheme: &str) -> Result<String, UrlSchemeError> {
    let mut characters = scheme.chars();
    let valid_first = characters
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic());
    if !valid_first
        || !characters.all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
        })
    {
        return Err(UrlSchemeError {
            scheme: scheme.to_owned(),
        });
    }
    Ok(scheme.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_url_scheme_policy() {
        let default = UrlSchemes::new();
        let custom = default.clone().allow("Matrix").expect("valid scheme");
        let denied = default.clone().deny("HTTP").expect("valid scheme");
        let only_custom = default.clone().only(["matrix"]).expect("valid scheme");
        let strict = default.clone().allow_relative(false);
        let cases = [
            ("path/to/page", &default, true),
            ("//example.test/path", &default, true),
            ("?query=one", &default, true),
            ("#fragment", &default, true),
            ("http://example.test", &default, true),
            ("HTTPS://example.test", &default, true),
            ("mailto:a@example.test", &default, true),
            ("tel:+123", &default, true),
            ("  \t\u{1}https://example.test", &default, true),
            ("java\tscript:alert(1)", &default, false),
            ("matrix:room/id", &custom, true),
            ("matrix:room/id", &default, false),
            ("http://example.test", &denied, false),
            ("https://example.test", &only_custom, false),
            ("matrix:room/id", &only_custom, true),
            ("/relative", &strict, false),
            ("https://example.test", &strict, true),
            ("javascript:alert(1)", &default.clone().allow_any(), true),
        ];
        for (url, policy, expected) in cases {
            assert_eq!(policy.is_allowed(url), expected, "{url:?}");
        }
        for invalid in ["", "1http", "http:", "ht tp", "h_ttp", "é"] {
            assert!(UrlSchemes::new().allow(invalid).is_err(), "{invalid:?}");
        }
    }
}
