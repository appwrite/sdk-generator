use super::{Error, ErrorKind};

/// Which `SecurityError` subclass an [`Error`] of kind [`ErrorKind::Security`] is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityDetail {
    /// A tag that is not on the allow-list.
    Tag(String),
    /// A filter that is not on the allow-list.
    Filter(String),
    /// A function that is not on the allow-list.
    Function(String),
    /// A test that is not on the allow-list.
    Test(String),
    /// A method call that is not allowed.
    Method {
        /// The class of the object.
        class: String,
        /// The method that was called.
        method: String,
    },
    /// A property read that is not allowed.
    Property {
        /// The class of the object.
        class: String,
        /// The property that was read.
        property: String,
    },
}

impl SecurityDetail {
    /// The PHP class name of the exception.
    pub fn php_class(&self) -> &'static str {
        match self {
            SecurityDetail::Tag(_) => "Twig\\Sandbox\\SecurityNotAllowedTagError",
            SecurityDetail::Filter(_) => "Twig\\Sandbox\\SecurityNotAllowedFilterError",
            SecurityDetail::Function(_) => "Twig\\Sandbox\\SecurityNotAllowedFunctionError",
            SecurityDetail::Test(_) => "Twig\\Sandbox\\SecurityNotAllowedTestError",
            SecurityDetail::Method { .. } => "Twig\\Sandbox\\SecurityNotAllowedMethodError",
            SecurityDetail::Property { .. } => "Twig\\Sandbox\\SecurityNotAllowedPropertyError",
        }
    }
}

impl Error {
    /// A sandbox violation of the given kind with its PHP message.
    pub fn not_allowed(detail: SecurityDetail) -> Self {
        let message = match &detail {
            SecurityDetail::Tag(t) => format!("Tag \"{t}\" is not allowed."),
            SecurityDetail::Filter(f) => format!("Filter \"{f}\" is not allowed."),
            SecurityDetail::Function(f) => format!("Function \"{f}\" is not allowed."),
            SecurityDetail::Test(t) => format!("Test \"{t}\" is not allowed."),
            SecurityDetail::Method { class, method } => {
                format!("Calling \"{method}\" method on a \"{class}\" object is not allowed.")
            }
            SecurityDetail::Property { class, property } => {
                format!("Calling \"{property}\" property on a \"{class}\" object is not allowed.")
            }
        };
        let mut e = Error::new(ErrorKind::Security, message);
        e.security = Some(Box::new(detail));
        e
    }

    /// A `\BadMethodCallException` thrown by a host `__call()`; attribute access on such an
    /// object returns `null` unless strict variables are on.
    pub fn bad_method_call(message: impl Into<String>) -> Self {
        let mut e = Error::runtime(message);
        e.bad_method_call = true;
        e
    }

    /// Whether this is the "calling method on a non-object" style failure that `defined` tests swallow.
    pub fn is_bad_method_call(&self) -> bool {
        self.bad_method_call
    }

    /// The subclass of a security error.
    pub fn security_detail(&self) -> Option<&SecurityDetail> {
        self.security.as_deref()
    }

    /// The PHP exception class of this error, including the `SecurityNotAllowed*Error` subclasses.
    pub fn php_class(&self) -> &'static str {
        match &self.security {
            Some(d) => d.php_class(),
            None => self.kind.php_class(),
        }
    }
}
