//! The environment: configuration, the extension registry and the entry
//! points that turn template source into an AST.

mod builder;
mod cache;
mod callable;
mod callable_info;
mod core_config;
mod environment;
mod extension;
mod limits;
mod module;
pub mod names;
mod registry;
pub(crate) mod reload;
#[cfg(test)]
mod tests;

pub use builder::EnvironmentBuilder;
pub use cache::{CacheLimit, CacheStats};
pub use callable::{
    Callable, CallableKind, CallableOptions, DeprecatedCallableInfo, Filter, Function,
    ParserCallable, SafeCallback, Test,
};
pub use core_config::{Clock, CoreConfig, Rng};
pub use environment::{Autoescape, Environment, EnvironmentOptions, StrategyCallback};
pub use extension::Extension;
pub use limits::Limits;
pub use module::Module;
pub use registry::{ExtensionSet, OrderedMap, match_wildcard};
