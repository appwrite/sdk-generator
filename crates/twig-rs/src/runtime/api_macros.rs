//! Calling the macros of a loaded template from the host (`Template::getMacroNamespace()`).

use super::api::{RenderOutput, TemplateRef};
use super::interp::Interp;
use super::scope::Scope;
use crate::error::Error;
use crate::value::{Array, Value};

impl TemplateRef<'_> {
    /// `getMacroNamespace()->has($name, [])`: whether the template (or a parent) declares the
    /// macro. The deprecations of the lookup are returned with the answer.
    pub fn has_macro(&self, name: &str) -> (bool, Vec<crate::deprecation::Deprecation>) {
        let mut interp = Interp::new(self.env);
        let found = interp.has_macro(&self.tpl, name, &Array::new());
        (found, interp.take_deprecations())
    }

    /// `getMacroNamespace()->call($name, $arguments, [], 1, $source)`. Positional arguments use
    /// integer keys, named ones their name.
    pub fn call_macro(&self, name: &str, arguments: &Array) -> Result<RenderOutput, Error> {
        let mut interp = Interp::new(self.env);
        let scope = Scope::new(Array::new(), self.tpl.clone());
        let value = interp.macro_call(&self.tpl, name, arguments, &scope, 1)?;
        let output = match value {
            Value::Markup(m) => m.content().to_owned(),
            Value::Str(s) => s.to_string(),
            _ => String::new(),
        };
        Ok(RenderOutput {
            output,
            deprecations: interp.take_deprecations(),
        })
    }
}
