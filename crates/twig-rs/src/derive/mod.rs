//! Runtime support for `#[derive(Template)]` (feature `derive`): [`TemplateDesc`] (where the
//! template text comes from), [`DerivedTemplate`] (the trait the derive implements), [`render`]
//! and [`TemplateSet`], a loader that makes derived templates reachable by `include`/`extends`.
//! See `docs/derive.md`.
//!
//! ```
//! use twig_rs::{Environment, Template, ToValue};
//!
//! #[derive(ToValue, Template)]
//! #[template(source = "Hello {{ name }}! {% for t in tags %}[{{ t }}]{% endfor %}")]
//! struct Greeting<'a> {
//!     name: &'a str,
//!     tags: Vec<&'a str>,
//! }
//!
//! let env = Environment::new(); // no loader needed: the struct brings its template
//! let html = Greeting { name: "Ada", tags: vec!["a", "b"] }.render(&env)?;
//! assert_eq!(html, "Hello Ada! [a][b]");
//! # Ok::<(), twig_rs::Error>(())
//! ```

mod desc;
mod render;
mod set;

pub use desc::TemplateDesc;
pub use render::{render, render_to};
pub use set::TemplateSet;

use crate::value::Array;

/// Implemented by `#[derive(Template)]`: the template of a struct and its context.
pub trait DerivedTemplate {
    /// Where the template text comes from (one `static` per struct).
    fn template() -> &'static TemplateDesc;

    /// The context: the struct's fields, as `#[derive(ToValue)]` would build it.
    fn context(&self) -> Array;
}
