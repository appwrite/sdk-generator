//! The engine error type: port of `Twig\Error\Error` as one struct with an [`ErrorKind`].
//! `Display` reproduces Twig's wording, e.g. `Unexpected "}" in "index.twig" at line 1 column 9.`

mod excerpt;
mod security;
mod suggestions;

use crate::source::Source;
use std::fmt;

pub use excerpt::SourceLine;
pub use security::SecurityDetail;
pub use suggestions::levenshtein;

/// Which Twig exception class an [`Error`] corresponds to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    /// `Twig\Error\SyntaxError`
    Syntax,
    /// `Twig\Error\RuntimeError`
    Runtime,
    /// `Twig\Error\LoaderError`
    Loader,
    /// `Twig\Sandbox\SecurityError` (and its subclasses)
    Security,
    /// A built-in feature that this engine does not implement yet. Never raised by
    /// PHP Twig; the conformance runner reports it as `skip: not-yet(<feature>)`.
    NotImplemented,
}

impl ErrorKind {
    /// The PHP class name used by the upstream fixtures.
    pub fn php_class(self) -> &'static str {
        match self {
            ErrorKind::Syntax => "Twig\\Error\\SyntaxError",
            ErrorKind::Runtime => "Twig\\Error\\RuntimeError",
            ErrorKind::Loader => "Twig\\Error\\LoaderError",
            ErrorKind::Security => "Twig\\Sandbox\\SecurityError",
            ErrorKind::NotImplemented => "twig-rs\\NotImplemented",
        }
    }
}

/// A Twig error with template name, line and optional column.
///
/// Boxed so that `Result<Value, Error>` stays as small as a `Value` (errors are rare, results are
/// returned for every evaluated node).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(Box<Repr>);

impl std::ops::Deref for Error {
    type Target = Repr;
    fn deref(&self) -> &Repr {
        &self.0
    }
}

impl std::ops::DerefMut for Error {
    fn deref_mut(&mut self) -> &mut Repr {
        &mut self.0
    }
}

/// The data of an [`Error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Repr {
    kind: ErrorKind,
    raw_message: String,
    line: Option<usize>,
    column: Option<usize>,
    template_name: Option<String>,
    source: Option<Source>,
    security: Option<Box<SecurityDetail>>,
    bad_method_call: bool,
}

impl Error {
    /// An error of `kind` with the raw (unlocated) message.
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self(Box::new(Repr {
            kind,
            raw_message: message.into(),
            line: None,
            column: None,
            template_name: None,
            source: None,
            security: None,
            bad_method_call: false,
        }))
    }

    /// A `Twig\Error\SyntaxError`.
    pub fn syntax(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Syntax, message)
    }

    /// A `Twig\Error\RuntimeError`.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Runtime, message)
    }

    /// A `Twig\Error\LoaderError`.
    pub fn loader(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Loader, message)
    }

    /// A `Twig\Sandbox\SecurityError`.
    pub fn security(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Security, message)
    }

    /// An unimplemented built-in; `feature` names it (`filter date`, `tag embed`, ...).
    pub fn not_implemented(feature: impl Into<String>) -> Self {
        Self::new(ErrorKind::NotImplemented, feature)
    }

    /// Sets the template line (builder style).
    pub fn at_line(mut self, line: usize) -> Self {
        self.line = Some(line);
        self
    }

    /// Sets the 1-based template column (builder style).
    pub fn at_column(mut self, column: Option<usize>) -> Self {
        self.column = column;
        self
    }

    /// Sets the template name and path from a source (builder style).
    pub fn in_source(mut self, source: &Source) -> Self {
        self.set_source(Some(source));
        self
    }

    /// Sets only the template name (builder style).
    pub fn in_template(mut self, name: impl Into<String>) -> Self {
        self.template_name = Some(name.into());
        self
    }

    /// Which Twig exception class this error corresponds to.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Whether this is a syntax error.
    pub fn is_syntax(&self) -> bool {
        self.kind == ErrorKind::Syntax
    }

    /// The message without template name, line and column.
    pub fn raw_message(&self) -> &str {
        &self.raw_message
    }

    /// The template line, `None` when unknown (PHP: `-1`).
    pub fn template_line(&self) -> Option<usize> {
        self.line
    }

    /// Sets the template line shown in the message (`setTemplateLine()`).
    pub fn set_template_line(&mut self, line: Option<usize>) {
        self.line = line;
    }

    /// The 1-based template column, if known.
    pub fn template_column(&self) -> Option<usize> {
        self.column
    }

    /// Sets the template column shown in the message.
    pub fn set_template_column(&mut self, column: Option<usize>) {
        self.column = column;
    }

    /// The name of the template the error occurred in.
    pub fn template_name(&self) -> Option<&str> {
        self.template_name.as_deref()
    }

    /// The file path of the template, when the loader knows one.
    pub fn template_path(&self) -> Option<&str> {
        self.source
            .as_ref()
            .map(Source::path)
            .filter(|p| !p.is_empty())
    }

    /// Sets the template name and path (`setSourceContext()`) and keeps the source itself for
    /// [`source`](Self::source) and [`source_excerpt`](Self::source_excerpt).
    pub fn set_source(&mut self, source: Option<&Source>) {
        self.template_name = source.map(|s| s.name().to_owned());
        self.source = source.cloned();
    }

    /// The source the error occurred in (`getSourceContext()`), when known.
    pub fn source(&self) -> Option<&Source> {
        self.source.as_ref()
    }

    /// Appends text to the raw message (e.g. a "Did you mean" suggestion).
    pub fn append_message(&mut self, text: &str) {
        self.raw_message.push_str(text);
    }

    /// The fully formatted message (same as `to_string()`).
    pub fn message(&self) -> String {
        self.to_string()
    }

    /// Appends ` Did you mean "a", "b"?` for the close matches in `items` (`addSuggestions()`).
    pub fn add_suggestions(&mut self, name: &str, items: &[&str]) {
        if let Some(text) = suggestions::suggestions(name, items) {
            self.append_message(&text);
        }
    }
}

impl fmt::Display for Error {
    /// Port of `Error::updateRepr()`: the final `.` or `?` of the raw message is
    /// moved behind the ` in "name" at line N column C` suffix.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let raw = self.raw_message.as_str();
        let (body, punctuation) = match raw.chars().last() {
            Some(c @ ('.' | '?')) => (&raw[..raw.len() - 1], Some(c)),
            _ => (raw, None),
        };
        f.write_str(body)?;
        if let Some(name) = self.template_name.as_deref()
            && !name.is_empty()
            && name != "0"
        {
            write!(f, " in \"{name}\"")?;
        }
        if let Some(line) = self.line.filter(|&l| l > 0) {
            write!(f, " at line {line}")?;
            if let Some(column) = self.column {
                write!(f, " column {column}")?;
            }
        }
        if let Some(c) = punctuation {
            write!(f, "{c}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod size_tests {
    /// Every evaluated node returns a `Result<Value, Error>`: it must not grow past a `Value`.
    #[test]
    fn result_of_value_stays_small() {
        assert!(std::mem::size_of::<super::Error>() <= 8);
        assert!(std::mem::size_of::<Result<crate::value::Value, super::Error>>() <= 32);
    }
}
