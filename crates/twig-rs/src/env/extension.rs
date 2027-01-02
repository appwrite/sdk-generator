use super::callable::{Filter, Function, Test};
use crate::ast::NodeVisitor;
use crate::parser::operators::ExpressionParser;
use crate::parser::tags::TokenParser;
use crate::sync::MaybeSendSync;
use std::sync::Arc;

/// A bundle of tags, filters, functions, tests, operators and node visitors.
///
/// Every method has an empty default; later registrations of the same name win, as in Twig.
pub trait Extension: MaybeSendSync {
    /// The identity of the extension (PHP uses the class name); registering
    /// two extensions with the same name is an error.
    fn name(&self) -> &str {
        std::any::type_name_of_val(self)
    }

    /// Tags this extension adds (`getTokenParsers()`).
    fn token_parsers(&self) -> Vec<Arc<dyn TokenParser>> {
        Vec::new()
    }

    /// Fresh visitors for one parse (visitors may keep per-traversal state).
    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        Vec::new()
    }

    /// Filters this extension adds (`getFilters()`).
    fn filters(&self) -> Vec<Filter> {
        Vec::new()
    }

    /// Tests this extension adds (`getTests()`).
    fn tests(&self) -> Vec<Test> {
        Vec::new()
    }

    /// Functions this extension adds (`getFunctions()`).
    fn functions(&self) -> Vec<Function> {
        Vec::new()
    }

    /// Operators: prefix and infix expression parsers.
    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        Vec::new()
    }

    /// Registers the runtime implementations of the filters, functions and tests of the
    /// extension (called by `Environment::add_extension`).
    fn register_natives(&self, _natives: &mut crate::runtime::Natives) {}

    /// The sandbox this extension installs (`SandboxExtension`).
    fn sandbox_config(&self) -> Option<crate::sandbox::SandboxConfig> {
        None
    }

    /// The charset codec this extension provides to its environment, if any.
    fn charset_codec(&self) -> Option<Arc<dyn crate::charset::CharsetCodec>> {
        None
    }

    /// Global variables (`GlobalsInterface::getGlobals()`). The result is cached by the
    /// environment until [`Environment::reset_globals`](crate::Environment::reset_globals);
    /// variables added with `Environment::add_global` take precedence.
    fn globals(&self) -> Vec<(String, crate::Value)> {
        Vec::new()
    }
}
