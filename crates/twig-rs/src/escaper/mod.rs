//! `EscaperRuntime`: the escaping strategies, custom escapers and safe classes.

mod css;
mod file_extension;
mod html;
mod html_attr;
mod js;
mod runtime;
mod url;
mod value;

pub use css::escape_css;
pub use file_extension::guess_strategy;
pub use html::{escape_html, escape_html_into};
pub use html_attr::escape_html_attr;
pub use js::escape_js;
pub use runtime::{BUILTIN_STRATEGIES, EscaperFn, EscaperRuntime, implied_strategies};
pub use url::escape_url;
pub(crate) use value::escape_value;

use crate::value::{Markup, Value};
use std::sync::Arc;

/// A `Markup` value from a string safe for every strategy.
pub fn markup(s: impl Into<String>) -> Value {
    Value::Markup(Arc::new(Markup::new(s)))
}
