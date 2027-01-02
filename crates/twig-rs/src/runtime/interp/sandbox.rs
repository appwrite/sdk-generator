//! Sandbox enforcement hooks of the interpreter (`SecurityChecker`).

use super::Interp;
use crate::error::Error;
use crate::runtime::template::Template;
use std::sync::Arc;

impl Interp<'_> {
    /// `SecurityChecker::isSandboxed()`: the sandbox is on for every template (global mode),
    /// or inside a `{% sandbox %}` section / sandboxed render.
    pub fn is_sandboxed(&self) -> bool {
        self.env
            .sandbox
            .as_ref()
            .is_some_and(|c| c.global || self.sandboxed)
    }

    /// Runs `f` with the sandbox enabled (`setSandboxed(true)` ... `setSandboxed(false)`).
    pub(crate) fn with_sandbox<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let already = self.sandboxed;
        self.sandboxed = true;
        let r = f(self);
        self.sandboxed = already;
        r
    }

    /// `Template::ensureSecurityChecked()`: tags, filters, functions and tests of the template.
    /// Every call re-runs the check, so the deprecations of non-strict mode repeat like in PHP.
    pub(crate) fn ensure_security_checked(&mut self, tpl: &Arc<Template>) -> Result<(), Error> {
        let env = self.env;
        let Some(config) = env.sandbox.as_ref().filter(|_| self.is_sandboxed()) else {
            return Ok(());
        };
        let usage = tpl.sandbox_usage();
        let outcome = config.policy.check_security(
            &usage.tag_names(),
            &usage.filter_names(),
            &usage.function_names(),
            &usage.test_names(),
        );
        self.deprecations.extend(outcome.deprecations);
        match outcome.error {
            None => Ok(()),
            Some(mut e) => {
                e.set_source(Some(&tpl.source));
                let line = e.security_detail().and_then(|d| usage.line_for(d));
                e.set_template_line(line);
                Err(e)
            }
        }
    }

    /// `Template::ensureTraitsAllowed()`: only the `use` tag, when the template resolves traits.
    pub(crate) fn ensure_traits_allowed(&mut self, tpl: &Arc<Template>) -> Result<(), Error> {
        let env = self.env;
        let Some(config) = env.sandbox.as_ref().filter(|_| self.is_sandboxed()) else {
            return Ok(());
        };
        let Some(line) = tpl.sandbox_usage().tag_line("use") else {
            return Ok(());
        };
        if !self.traits_checked.insert(tpl.id) {
            return Ok(());
        }
        let outcome = config
            .policy
            .check_security(&["use".to_owned()], &[], &[], &[]);
        self.deprecations.extend(outcome.deprecations);
        match outcome.error {
            None => Ok(()),
            Some(mut e) => {
                e.set_source(Some(&tpl.source));
                e.set_template_line(Some(line));
                Err(e)
            }
        }
    }
}
