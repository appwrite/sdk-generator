//! Filter, function and test metadata (`TwigFilter`, `TwigFunction`, `TwigTest`).
//!
//! Names may contain `*` wildcards (`*_path`); matched parts become the dynamic arguments.

use crate::ast::{Node, NodeKind};
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::parser::Parser;
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;

pub use super::callable_info::{CallableKind, DeprecatedCallableInfo};

/// A function that parses its own arguments (`parser_callable`).
pub type ParserCallable =
    Arc<dyn Fn(&mut Parser<'_>, Node, usize) -> Result<Node, Error> + Send + Sync>;

/// Computes the `is_safe` strategies from the filter/function arguments.
pub type SafeCallback = Arc<dyn Fn(&Node) -> Vec<String> + Send + Sync>;

/// The option set shared by filters, functions and tests.
#[derive(Clone, Default)]
pub struct CallableOptions {
    /// Pass the environment as the first native argument (`needs_environment`).
    pub needs_environment: bool,
    /// Pass the template context (`needs_context`).
    pub needs_context: bool,
    /// Pass the environment charset (`needs_charset`).
    pub needs_charset: bool,
    /// Pass whether the call runs sandboxed (`needs_is_sandboxed`).
    pub needs_is_sandboxed: bool,
    /// The last parameter collects the remaining arguments (`is_variadic`).
    pub is_variadic: bool,
    /// Skip the sandbox allow-list check for this callable.
    pub always_allowed_in_sandbox: bool,
    /// Set when using the callable emits a deprecation.
    pub deprecation_info: Option<DeprecatedCallableInfo>,
    /// `is_safe`: `None` when the option is not set.
    pub is_safe: Option<Vec<String>>,
    /// Computes the safe strategies from the call arguments (`is_safe_callback`).
    pub is_safe_callback: Option<SafeCallback>,
    /// Strategy to escape the input with before the filter runs (`pre_escape`).
    pub pre_escape: Option<String>,
    /// Strategies whose safety the filter keeps (`preserves_safety`).
    pub preserves_safety: Option<Vec<String>>,
    /// `node_class`: `None` selects the default node class of the callable type.
    pub node_class: Option<NodeKind>,
    /// A hook that parses the call arguments itself (`parser_callable`).
    pub parser_callable: Option<ParserCallable>,
    /// Tests only: the test takes exactly one argument without parentheses.
    pub one_mandatory_argument: bool,
}

impl fmt::Debug for CallableOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallableOptions")
            .field("needs_environment", &self.needs_environment)
            .field("needs_context", &self.needs_context)
            .field("needs_charset", &self.needs_charset)
            .field("needs_is_sandboxed", &self.needs_is_sandboxed)
            .field("is_variadic", &self.is_variadic)
            .field("always_allowed_in_sandbox", &self.always_allowed_in_sandbox)
            .field("deprecation_info", &self.deprecation_info)
            .field("is_safe", &self.is_safe)
            .field("is_safe_callback", &self.is_safe_callback.is_some())
            .field("pre_escape", &self.pre_escape)
            .field("preserves_safety", &self.preserves_safety)
            .field("node_class", &self.node_class)
            .field("parser_callable", &self.parser_callable.is_some())
            .field("one_mandatory_argument", &self.one_mandatory_argument)
            .finish()
    }
}

impl PartialEq for CallableOptions {
    fn eq(&self, o: &Self) -> bool {
        self.needs_environment == o.needs_environment
            && self.needs_context == o.needs_context
            && self.needs_charset == o.needs_charset
            && self.needs_is_sandboxed == o.needs_is_sandboxed
            && self.is_variadic == o.is_variadic
            && self.always_allowed_in_sandbox == o.always_allowed_in_sandbox
            && self.deprecation_info == o.deprecation_info
            && self.is_safe == o.is_safe
            && self.is_safe_callback.is_some() == o.is_safe_callback.is_some()
            && self.pre_escape == o.pre_escape
            && self.preserves_safety == o.preserves_safety
            && self.node_class == o.node_class
            && self.parser_callable.is_some() == o.parser_callable.is_some()
            && self.one_mandatory_argument == o.one_mandatory_argument
    }
}

/// What `AbstractTwigCallable` holds, shared by the three callable types.
#[derive(Debug, Clone, PartialEq)]
pub struct Callable {
    kind: CallableKind,
    name: String,
    dynamic_name: String,
    arguments: Vec<String>,
    options: CallableOptions,
}

impl Callable {
    fn new(kind: CallableKind, name: &str, options: CallableOptions) -> Self {
        Callable {
            kind,
            name: name.to_owned(),
            dynamic_name: name.to_owned(),
            arguments: Vec::new(),
            options,
        }
    }

    /// Whether this is a filter, function or test.
    pub fn kind(&self) -> CallableKind {
        self.kind
    }

    /// The name used in the template (the concrete name for wildcard matches).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The registered name (with the `*` wildcards).
    pub fn dynamic_name(&self) -> &str {
        &self.dynamic_name
    }

    /// The parts matched by the `*` wildcards.
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// The configured options.
    pub fn options(&self) -> &CallableOptions {
        &self.options
    }

    /// Whether the native gets the environment (`needsEnvironment()`).
    pub fn requires_environment(&self) -> bool {
        self.options.needs_environment
    }

    /// Whether the native gets the context (`needsContext()`).
    pub fn requires_context(&self) -> bool {
        self.options.needs_context
    }

    /// Whether the native gets the charset (`needsCharset()`).
    pub fn requires_charset(&self) -> bool {
        self.options.needs_charset
    }

    /// Whether the native gets the sandbox flag.
    pub fn requires_is_sandboxed(&self) -> bool {
        self.options.needs_is_sandboxed
    }

    /// Whether the last parameter is variadic (`isVariadic()`).
    pub fn is_variadic(&self) -> bool {
        self.options.is_variadic
    }

    /// Whether the sandbox allow-list is bypassed (`isAlwaysAllowedInSandbox()`).
    pub fn is_always_allowed_in_sandbox(&self) -> bool {
        self.options.always_allowed_in_sandbox
    }

    /// Whether using the callable is deprecated (`isDeprecated()`).
    pub fn is_deprecated(&self) -> bool {
        self.options.deprecation_info.is_some()
    }

    /// The deprecation to report when the callable is used, if it is deprecated.
    pub fn deprecation(&self, file: Option<&str>, line: Option<usize>) -> Option<Deprecation> {
        self.options
            .deprecation_info
            .as_ref()
            .map(|info| info.deprecation(self.kind, &self.name, file, line))
    }

    /// `withDynamicArguments()`: a copy bound to a concrete name.
    pub fn with_dynamic_arguments(&self, name: &str, arguments: Vec<String>) -> Self {
        let mut copy = self.clone();
        copy.name = name.to_owned();
        copy.arguments = arguments;
        copy
    }

    /// `getMinimalNumberOfRequiredArguments()`.
    pub fn minimal_number_of_required_arguments(&self) -> usize {
        let o = &self.options;
        usize::from(o.needs_charset)
            + usize::from(o.needs_environment)
            + usize::from(o.needs_context)
            + usize::from(o.needs_is_sandboxed)
            + self.arguments.len()
            + usize::from(self.kind != CallableKind::Function)
    }
}

macro_rules! callable_type {
    ($(#[$doc:meta])* $name:ident, $kind:expr) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq)]
        pub struct $name(Callable);

        impl $name {
            /// A callable named `name` with default options.
            pub fn new(name: &str) -> Self {
                Self(Callable::new($kind, name, CallableOptions::default()))
            }

            /// A callable named `name` with explicit options.
            pub fn with_options(name: &str, options: CallableOptions) -> Self {
                Self(Callable::new($kind, name, options))
            }

            /// A copy bound to a concrete name (see [`Callable::with_dynamic_arguments`]).
            pub fn with_dynamic_arguments(&self, name: &str, arguments: Vec<String>) -> Self {
                Self(self.0.with_dynamic_arguments(name, arguments))
            }

            fn options_mut(&mut self) -> &mut CallableOptions {
                &mut self.0.options
            }

            /// Passes the environment to the native (`needs_environment`).
            pub fn needs_environment(mut self) -> Self {
                self.options_mut().needs_environment = true;
                self
            }

            /// Passes the template context to the native (`needs_context`).
            pub fn needs_context(mut self) -> Self {
                self.options_mut().needs_context = true;
                self
            }

            /// Passes the charset to the native (`needs_charset`).
            pub fn needs_charset(mut self) -> Self {
                self.options_mut().needs_charset = true;
                self
            }

            /// Passes the sandbox flag to the native (`needs_is_sandboxed`).
            pub fn needs_is_sandboxed(mut self) -> Self {
                self.options_mut().needs_is_sandboxed = true;
                self
            }

            /// Marks the last parameter as variadic (`is_variadic`).
            pub fn variadic(mut self) -> Self {
                self.options_mut().is_variadic = true;
                self
            }

            /// Exempts the callable from the sandbox allow-list.
            pub fn always_allowed_in_sandbox(mut self) -> Self {
                self.options_mut().always_allowed_in_sandbox = true;
                self
            }

            /// Marks the callable deprecated (`deprecation_info`).
            pub fn deprecated(mut self, info: DeprecatedCallableInfo) -> Self {
                self.options_mut().deprecation_info = Some(info);
                self
            }

            /// Compiles calls to this node kind instead of the generic call node (`node_class`).
            pub fn node_class(mut self, kind: NodeKind) -> Self {
                self.options_mut().node_class = Some(kind);
                self
            }
        }

        impl Deref for $name {
            type Target = Callable;

            fn deref(&self) -> &Callable {
                &self.0
            }
        }
    };
}

callable_type!(
    /// `Twig\TwigFilter`.
    Filter,
    CallableKind::Filter
);
callable_type!(
    /// `Twig\TwigFunction`.
    Function,
    CallableKind::Function
);
callable_type!(
    /// `Twig\TwigTest`.
    Test,
    CallableKind::Test
);

impl Filter {
    /// Declares the output safe for `strategies` (`is_safe`).
    pub fn is_safe(mut self, strategies: &[&str]) -> Self {
        self.options_mut().is_safe = Some(strategies.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    /// Computes the safe strategies per call (`is_safe_callback`).
    pub fn is_safe_callback(mut self, callback: SafeCallback) -> Self {
        self.options_mut().is_safe_callback = Some(callback);
        self
    }

    /// Escapes the input with `strategy` before the filter runs (`pre_escape`).
    pub fn pre_escape(mut self, strategy: &str) -> Self {
        self.options_mut().pre_escape = Some(strategy.to_owned());
        self
    }

    /// Keeps the safety of the input for `strategies` (`preserves_safety`).
    pub fn preserves_safety(mut self, strategies: &[&str]) -> Self {
        self.options_mut().preserves_safety =
            Some(strategies.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    /// `getNodeClass()`: the node built for a call of this filter.
    pub fn node_kind(&self) -> NodeKind {
        self.options()
            .node_class
            .unwrap_or(NodeKind::FilterExpression)
    }

    /// `getPreEscape()`.
    pub fn pre_escape_strategy(&self) -> Option<&str> {
        self.options().pre_escape.as_deref()
    }

    /// `getSafe()`: the strategies the filter result is safe for.
    pub fn safe_strategies(&self, args: &Node) -> Vec<String> {
        let o = self.options();
        if let Some(safe) = &o.is_safe {
            return safe.clone();
        }
        match &o.is_safe_callback {
            Some(callback) => callback(args),
            None => Vec::new(),
        }
    }

    /// `getPreservesSafety()`.
    pub fn preserved_safety(&self) -> &[String] {
        self.options().preserves_safety.as_deref().unwrap_or(&[])
    }
}

impl Function {
    /// Declares the output safe for `strategies` (`is_safe`).
    pub fn is_safe(mut self, strategies: &[&str]) -> Self {
        self.options_mut().is_safe = Some(strategies.iter().map(|s| (*s).to_owned()).collect());
        self
    }

    /// Computes the safe strategies per call (`is_safe_callback`).
    pub fn is_safe_callback(mut self, callback: SafeCallback) -> Self {
        self.options_mut().is_safe_callback = Some(callback);
        self
    }

    /// Lets `callable` parse the call arguments (`parser_callable`).
    pub fn parser_callable(mut self, callable: ParserCallable) -> Self {
        self.options_mut().parser_callable = Some(callable);
        self
    }

    /// `getNodeClass()`: the node built for a call of this function.
    pub fn node_kind(&self) -> NodeKind {
        self.options()
            .node_class
            .unwrap_or(NodeKind::FunctionExpression)
    }

    /// The strategies the output is safe for, given the call `args` (`getSafe()`).
    pub fn safe_strategies(&self, args: &Node) -> Vec<String> {
        let o = self.options();
        if let Some(safe) = &o.is_safe {
            return safe.clone();
        }
        match &o.is_safe_callback {
            Some(callback) => callback(args),
            None => Vec::new(),
        }
    }
}

impl Test {
    /// Requires exactly one argument (`one_mandatory_argument`, used by `escape`-like tests).
    pub fn one_mandatory_argument(mut self) -> Self {
        self.options_mut().one_mandatory_argument = true;
        self
    }

    /// `hasOneMandatoryArgument()`.
    pub fn has_one_mandatory_argument(&self) -> bool {
        self.options().one_mandatory_argument
    }

    /// `getNodeClass()`: the node built for a use of this test.
    pub fn node_kind(&self) -> NodeKind {
        self.options()
            .node_class
            .unwrap_or(NodeKind::TestExpression)
    }
}
