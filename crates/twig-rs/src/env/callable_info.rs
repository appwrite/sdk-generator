//! `CallableKind` and `DeprecatedCallableInfo` (`Twig\DeprecatedCallableInfo`).

use crate::deprecation::Deprecation;

/// The kind of a callable, used in deprecation messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallableKind {
    /// A filter (`{{ x|name }}`).
    Filter,
    /// A function (`{{ name() }}`).
    Function,
    /// A test (`{% if x is name %}`).
    Test,
}

impl CallableKind {
    /// The lowercase kind name used in messages (`filter`, `function`, `test`).
    pub fn as_str(self) -> &'static str {
        match self {
            CallableKind::Filter => "filter",
            CallableKind::Function => "function",
            CallableKind::Test => "test",
        }
    }
}

/// `Twig\DeprecatedCallableInfo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeprecatedCallableInfo {
    /// The package that deprecated the callable.
    pub package: String,
    /// The package version that introduced the deprecation.
    pub version: String,
    /// The name of the replacement callable, if any.
    pub alt_name: Option<String>,
    /// The package of the replacement callable, if it differs.
    pub alt_package: Option<String>,
    /// The version of the replacement package, if it differs.
    pub alt_version: Option<String>,
}

impl DeprecatedCallableInfo {
    /// Deprecation info for `package` since `version` (`DeprecatedCallableInfo`).
    pub fn new(package: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            package: package.into(),
            version: version.into(),
            alt_name: None,
            alt_package: None,
            alt_version: None,
        }
    }

    /// The deprecation Twig triggers when the callable is used.
    pub fn deprecation(
        &self,
        kind: CallableKind,
        name: &str,
        file: Option<&str>,
        line: Option<usize>,
    ) -> Deprecation {
        let mut ty = kind.as_str().to_owned();
        if let Some(first) = ty.get_mut(0..1) {
            first.make_ascii_uppercase();
        }
        let mut message = format!("Twig {ty} \"{name}\" is deprecated");
        if let Some(alt) = self.alt_name.as_deref().filter(|a| !a.is_empty()) {
            message.push_str(&format!("; use \"{alt}\""));
            if let Some(pkg) = self.alt_package.as_deref().filter(|p| !p.is_empty()) {
                message.push_str(&format!(" from the \"{pkg}\" package"));
            }
            if let Some(v) = self.alt_version.as_deref().filter(|v| !v.is_empty()) {
                message.push_str(&format!(" (available since version {v})"));
            }
            message.push_str(" instead");
        }
        if let Some(file) = file.filter(|f| !f.is_empty()) {
            message.push_str(&format!(" in {file}"));
            if let Some(line) = line.filter(|l| *l > 0) {
                message.push_str(&format!(" at line {line}"));
            }
        }
        message.push('.');
        Deprecation::new(self.package.clone(), self.version.clone(), message)
    }
}
