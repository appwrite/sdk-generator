use crate::deprecation::Deprecation;
use crate::error::{Error, SecurityDetail};
use crate::value::{Object, Policy};
use std::collections::HashMap;

/// The allow-lists of a sandbox. Everything not listed is rejected, except what the
/// non-strict (3.x) mode keeps always allowed with a deprecation.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SecurityPolicy {
    /// Tags templates may use.
    pub allowed_tags: Vec<String>,
    /// Filters templates may use.
    pub allowed_filters: Vec<String>,
    /// Class name to allowed methods (lowercase).
    pub allowed_methods: HashMap<String, Vec<String>>,
    /// Class name to allowed properties.
    pub allowed_properties: HashMap<String, Vec<String>>,
    /// Functions templates may use.
    pub allowed_functions: Vec<String>,
    /// Tests templates may use.
    pub allowed_tests: Vec<String>,
    strict: bool,
}

/// The result of `checkSecurity()`: the deprecations raised before the first violation (if any).
#[derive(Debug, Default)]
pub struct CheckOutcome {
    /// Deprecations raised while checking.
    pub deprecations: Vec<Deprecation>,
    /// The first violation, if any.
    pub error: Option<Error>,
}

/// A sandbox attached to an environment (`SandboxExtension`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxConfig {
    /// The policy in force.
    pub policy: SecurityPolicy,
    /// Sandbox every template, not only those rendered through `{% sandbox %}` / `render_sandboxed`.
    pub global: bool,
}

fn owned(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

impl SecurityPolicy {
    /// An empty, non-strict policy: nothing is allowed.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allows the given tags.
    pub fn with_tags(mut self, tags: &[&str]) -> Self {
        self.allowed_tags = owned(tags);
        self
    }

    /// Allows the given filters.
    pub fn with_filters(mut self, filters: &[&str]) -> Self {
        self.allowed_filters = owned(filters);
        self
    }

    /// Allows the given functions.
    pub fn with_functions(mut self, functions: &[&str]) -> Self {
        self.allowed_functions = owned(functions);
        self
    }

    /// Allows the given tests.
    pub fn with_tests(mut self, tests: &[&str]) -> Self {
        self.allowed_tests = owned(tests);
        self
    }

    /// Allows methods of `class` (`setAllowedMethods`: names are lowercased).
    pub fn with_methods(mut self, class: &str, methods: &[&str]) -> Self {
        let lower = methods.iter().map(|m| m.to_lowercase()).collect();
        self.allowed_methods.insert(class.to_owned(), lower);
        self
    }

    /// Allows properties of `class` (case-sensitive).
    pub fn with_properties(mut self, class: &str, properties: &[&str]) -> Self {
        self.allowed_properties
            .insert(class.to_owned(), owned(properties));
        self
    }

    /// `setStrict()`: no implicit allowances (the Twig 4.0 behaviour).
    pub fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }

    /// Whether the policy is strict (3.31 defaults are not applied).
    pub fn is_strict(&self) -> bool {
        self.strict
    }

    /// `checkSecurity($tags, $filters, $functions, $tests)`. Stops at the first violation;
    /// the deprecations raised until then are returned either way.
    pub fn check_security(
        &self,
        tags: &[String],
        filters: &[String],
        functions: &[String],
        tests: &[String],
    ) -> CheckOutcome {
        let mut out = CheckOutcome::default();
        let allowed = |list: &[String], name: &str| list.iter().any(|a| a == name);
        let always = |this: &mut CheckOutcome, version: &str, msg: String| {
            this.deprecations.push(Deprecation::twig(version, msg));
        };
        for tag in tags {
            if allowed(&self.allowed_tags, tag) {
                continue;
            }
            match tag.as_str() {
                "extends" | "use" if !self.strict => always(
                    &mut out,
                    "3.12",
                    format!(
                        "The \"{tag}\" tag is always allowed in sandboxes, but won't be in 4.0, please enable it explicitly in your sandbox policy if needed (or enable strict mode on the security policy to opt-in to the 4.0 behavior now)."
                    ),
                ),
                _ => {
                    out.error = Some(Error::not_allowed(SecurityDetail::Tag(tag.clone())));
                    return out;
                }
            }
        }
        for filter in filters {
            if !allowed(&self.allowed_filters, filter) {
                out.error = Some(Error::not_allowed(SecurityDetail::Filter(filter.clone())));
                return out;
            }
        }
        for function in functions {
            if allowed(&self.allowed_functions, function) {
                continue;
            }
            match function.as_str() {
                "parent" | "block" | "attribute" if !self.strict => always(
                    &mut out,
                    "3.27",
                    format!(
                        "The \"{function}\" function is always allowed in sandboxes, but won't be in 4.0, please enable it explicitly in your sandbox policy if needed (or enable strict mode on the security policy to opt-in to the 4.0 behavior now)."
                    ),
                ),
                _ => {
                    out.error = Some(Error::not_allowed(SecurityDetail::Function(
                        function.clone(),
                    )));
                    return out;
                }
            }
        }
        for test in tests {
            if allowed(&self.allowed_tests, test) {
                continue;
            }
            if self.strict {
                out.error = Some(Error::not_allowed(SecurityDetail::Test(test.clone())));
                return out;
            }
            always(
                &mut out,
                "3.28",
                format!(
                    "The \"{test}\" test is always allowed in sandboxes, but won't be in 4.0, please enable it explicitly in your sandbox policy if needed (or enable strict mode on the security policy to opt-in to the 4.0 behavior now)."
                ),
            );
        }
        out
    }
}

impl Policy for SecurityPolicy {
    fn check_method_allowed(&self, object: &dyn Object, method: &str) -> Result<(), Error> {
        let method = method.to_lowercase();
        let allowed = self
            .allowed_methods
            .iter()
            .any(|(class, methods)| object.is_instance_of(class) && methods.contains(&method));
        if allowed {
            return Ok(());
        }
        Err(Error::not_allowed(SecurityDetail::Method {
            class: object.type_name().to_owned(),
            method,
        }))
    }

    fn check_property_allowed(&self, object: &dyn Object, property: &str) -> Result<(), Error> {
        let allowed = self.allowed_properties.iter().any(|(class, properties)| {
            object.is_instance_of(class) && properties.iter().any(|p| p == property)
        });
        if allowed {
            return Ok(());
        }
        Err(Error::not_allowed(SecurityDetail::Property {
            class: object.type_name().to_owned(),
            property: property.to_owned(),
        }))
    }

    fn check_to_string_allowed(&self, object: &dyn Object) -> Result<(), Error> {
        self.check_method_allowed(object, "__toString")
    }
}
