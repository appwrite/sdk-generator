//! `Twig\Extension\SandboxExtension`: the `sandbox` tag and the security policy of the environment.

use crate::env::Extension;
use crate::parser::tags::{SandboxTokenParser, TokenParser};
use crate::sandbox::SandboxConfig;
pub use crate::sandbox::SecurityPolicy;
use std::sync::Arc;

#[derive(Debug, Default, Clone)]
/// `Twig\Extension\SandboxExtension`: enforces a [`SecurityPolicy`] on tags, filters, functions, tests, methods and properties.
pub struct SandboxExtension {
    config: SandboxConfig,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        SandboxConfig {
            policy: SecurityPolicy::new(),
            global: false,
        }
    }
}

impl SandboxExtension {
    /// `new SandboxExtension($policy, $sandboxed)`: `sandboxed` enables the sandbox for every
    /// template.
    pub fn new(policy: SecurityPolicy, sandboxed: bool) -> Self {
        Self {
            config: SandboxConfig {
                policy,
                global: sandboxed,
            },
        }
    }

    /// The active security policy.
    pub fn policy(&self) -> &SecurityPolicy {
        &self.config.policy
    }

    /// Whether the sandbox is globally enabled.
    pub fn is_globally_sandboxed(&self) -> bool {
        self.config.global
    }
}

impl Extension for SandboxExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\SandboxExtension"
    }

    fn token_parsers(&self) -> Vec<Arc<dyn TokenParser>> {
        vec![Arc::new(SandboxTokenParser)]
    }

    fn sandbox_config(&self) -> Option<SandboxConfig> {
        Some(self.config.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_the_sandbox_tag_only() {
        let ext = SandboxExtension::new(SecurityPolicy::new().with_functions(&["dump"]), false);
        let parsers = ext.token_parsers();
        assert_eq!(parsers.len(), 1);
        assert_eq!(parsers[0].tag(), "sandbox");
        assert!(ext.functions().is_empty() && ext.filters().is_empty() && ext.tests().is_empty());
        assert_eq!(ext.policy().allowed_functions, ["dump"]);
        assert!(!ext.is_globally_sandboxed());
        assert_eq!(ext.name(), "Twig\\Extension\\SandboxExtension");
        let config = ext.sandbox_config().unwrap();
        assert_eq!(config.policy.allowed_functions, ["dump"]);
        assert!(!config.global);
        assert!(SandboxExtension::default().sandbox_config().is_some());
    }
}
