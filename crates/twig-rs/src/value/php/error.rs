//! Errors raised by PHP semantics.

use crate::error::Error;
use std::fmt;

/// A PHP exception (`TypeError`, `DivisionByZeroError`, ...) or a Twig error
/// that passed through a PHP operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PhpError {
    Exception {
        class: &'static str,
        message: String,
    },
    Twig(Error),
}

impl PhpError {
    pub fn exception(class: &'static str, message: impl Into<String>) -> Self {
        PhpError::Exception {
            class,
            message: message.into(),
        }
    }

    pub fn type_error(message: impl Into<String>) -> Self {
        Self::exception("TypeError", message)
    }

    pub fn unsupported_operands(left: &str, op: &str, right: &str) -> Self {
        Self::type_error(format!("Unsupported operand types: {left} {op} {right}"))
    }

    /// The `Class: message` form used in golden files.
    pub fn describe(&self) -> String {
        match self {
            PhpError::Exception { class, message } => format!("{class}: {message}"),
            PhpError::Twig(e) => format!("Twig: {}", e.raw_message()),
        }
    }
}

impl fmt::Display for PhpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.describe())
    }
}

impl std::error::Error for PhpError {}

impl From<Error> for PhpError {
    fn from(e: Error) -> Self {
        PhpError::Twig(e)
    }
}

impl From<PhpError> for Error {
    /// `Template::render()` wraps any PHP throwable in a `RuntimeError`.
    fn from(e: PhpError) -> Self {
        match e {
            PhpError::Twig(e) => e,
            PhpError::Exception { message, .. } => Error::runtime(format!(
                "An exception has been thrown during the rendering of a template (\"{message}\")."
            )),
        }
    }
}
