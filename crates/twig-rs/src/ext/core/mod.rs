//! `Twig\Extension\CoreExtension`: tags, operators, filters, functions and tests.

#[cfg(feature = "date")]
pub mod date;
mod enums;
#[doc(hidden)]
pub mod filters;
mod filters_meta;
mod function_parsers;
#[doc(hidden)]
pub mod functions;
mod functions_meta;
mod operators;
mod random;
#[doc(hidden)]
pub mod tests;
mod tests_meta;
mod util;

#[cfg(feature = "date")]
pub(crate) use date::validate_timezone;
pub(crate) use enums::check_enum_calls;
pub use enums::{EnumCase, EnumDef};
pub use operators::expression_parsers;
pub use random::{MtRand, rand_range, seeded_rng, system_clock, system_rng};

/// Without the `date` feature timezones cannot be validated or used.
#[cfg(not(feature = "date"))]
pub(crate) fn validate_timezone(_name: &str) -> Result<(), String> {
    Err("timezone support requires the \"date\" feature of twig-rs".to_owned())
}

/// Registers the runtime implementations of the core filters, functions and tests.
pub fn register_natives(n: &mut crate::runtime::Natives) {
    filters::register(n);
    functions::register(n);
    tests::register(n);
    random::register(n);
    enums::register(n);
    #[cfg(feature = "date")]
    date::register(n);
}

use crate::ast::NodeVisitor;
use crate::ast::visitors::CorrectnessNodeVisitor;
use crate::env::{Extension, Filter, Function, Test};
use crate::parser::operators::ExpressionParser;
use crate::parser::tags::{TokenParser, core_token_parsers};
use std::sync::Arc;

/// The extension that is always registered first.
#[derive(Debug, Default, Clone)]
pub struct CoreExtension;

impl Extension for CoreExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\CoreExtension"
    }

    fn token_parsers(&self) -> Vec<Arc<dyn TokenParser>> {
        core_token_parsers()
    }

    fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        vec![Box::new(CorrectnessNodeVisitor::new())]
    }

    fn filters(&self) -> Vec<Filter> {
        filters_meta::filters()
    }

    fn functions(&self) -> Vec<Function> {
        functions_meta::functions()
    }

    fn tests(&self) -> Vec<Test> {
        tests_meta::tests()
    }

    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        operators::expression_parsers()
    }
}
