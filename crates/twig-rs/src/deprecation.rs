//! Deprecation notices collected during lexing and parsing.

use std::fmt;

/// A deprecation notice, equivalent to PHP's `trigger_deprecation()` call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deprecation {
    /// The Composer package that deprecates the feature, e.g. `twig/twig`.
    pub package: String,
    /// The package version that introduced the deprecation, e.g. `3.12`.
    pub version: String,
    /// The formatted message.
    pub message: String,
}

impl Deprecation {
    /// Creates a deprecation notice for template `name` at `line`.
    pub fn new(
        package: impl Into<String>,
        version: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            package: package.into(),
            version: version.into(),
            message: message.into(),
        }
    }

    /// A deprecation of the `twig/twig` package.
    pub fn twig(version: &str, message: impl Into<String>) -> Self {
        Self::new("twig/twig", version, message)
    }
}

impl fmt::Display for Deprecation {
    /// Renders as `Since twig/twig 3.12: <message>`, like Symfony's deprecation contracts.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Since {} {}: {}",
            self.package, self.version, self.message
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_matches_symfony_format() {
        let d = Deprecation::twig("3.12", "Something is deprecated.");
        assert_eq!(
            d.to_string(),
            "Since twig/twig 3.12: Something is deprecated."
        );
        assert_eq!(d.package, "twig/twig");
    }
}
