//! Generate Appwrite SDKs from an OpenAPI document and Twig templates.
//!
//! [`Generator`] renders the templates of a [`Language`] for the services,
//! methods and models that [`Api`] reads from the document. The PHP generator
//! in `src/SDK` renders the same templates, and `bin/parity` compares what the
//! two write.

#![warn(missing_docs)]

mod api;
mod case;
mod endpoint;
mod error;
/// What an SDK leaves out.
pub mod exclusions;
mod extension;
mod file;
mod filters;
mod generator;
/// The languages and formats SDKs are generated in.
pub mod language;
mod node;
mod pattern;
mod permission;
mod query;
mod safety;
mod settings;
mod subject;
mod template;

pub use api::{Api, Case, Service};
pub use endpoint::{Endpoint, MethodType};
pub use error::{Error, Result};
pub use exclusions::Exclusions;
pub use file::{File, Scope};
pub use filters::{Arguments, Filters};
pub use generator::Generator;
pub use language::Language;
pub use node::Node;
pub use settings::Settings;
pub use subject::{SchemaType, Subject};
