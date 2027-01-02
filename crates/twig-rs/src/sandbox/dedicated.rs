use super::SecurityPolicy;
use crate::env::Environment;
use crate::error::Error;
use crate::ext::SandboxExtension;
use crate::runtime::TemplateRef;
use crate::sync::MaybeSendSync;
use crate::value::Array;

/// What `render_sandboxed()` needs from the host (`SandboxBridgeRuntime`'s `SandboxInterface`).
pub trait SandboxRuntime: MaybeSendSync {
    /// Renders template `name` with `context` under the sandbox.
    fn render(&self, name: &str, context: &Array) -> Result<String, Error>;
}

/// An environment dedicated to untrusted templates; everything rendered through it is sandboxed.
pub struct Sandbox {
    env: Environment,
}

impl Sandbox {
    /// `new Sandbox($env, $policy)`. The policy must be strict and the environment must not have
    /// a sandbox yet (these are the `LogicException`s of PHP).
    pub fn new(mut env: Environment, policy: SecurityPolicy) -> Result<Sandbox, String> {
        if !policy.is_strict() {
            return Err("The sandbox requires a strict security policy, call \"setStrict(true)\" on a dedicated policy for this sandbox.".to_owned());
        }
        let dedicated = || {
            "The environment passed to \"Twig\\Sandbox\\Sandbox\" must be dedicated to it: pass a freshly built environment that has no \"Twig\\Extension\\SandboxExtension\" registered and has not been used yet.".to_owned()
        };
        if env.has_loaded_templates() {
            return Err(dedicated());
        }
        env.add_extension(SandboxExtension::new(policy, true))
            .map_err(|_| dedicated())?;
        Ok(Sandbox { env })
    }

    /// The dedicated environment (to inspect or to load templates).
    pub fn environment(&self) -> &Environment {
        &self.env
    }

    /// The dedicated environment for further configuration (filters, functions, globals, loader).
    pub fn environment_mut(&mut self) -> &mut Environment {
        &mut self.env
    }

    /// Renders template `name` under the sandbox policy.
    pub fn render(&self, name: &str, context: &Array) -> Result<String, Error> {
        self.env.render(name, context)
    }

    /// Streams template output to `writer` under the sandbox policy.
    pub fn render_to_writer(
        &self,
        name: &str,
        context: impl AsRef<Array>,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), Error> {
        self.env.render_to_writer(name, context, writer)
    }

    /// Renders template `name` with any `serde::Serialize` map or struct under the sandbox policy.
    #[cfg(feature = "serde")]
    pub fn render_serialize<T: serde::Serialize + ?Sized>(
        &self,
        name: &str,
        context: &T,
    ) -> Result<String, Error> {
        self.env.render_serialize(name, context)
    }

    /// Renders one block of template `name` under the sandbox policy.
    pub fn render_block(&self, name: &str, block: &str, context: &Array) -> Result<String, Error> {
        self.env.load(name)?.render_block(block, context)
    }

    /// `createTemplate()`: a template from a string, rendered under the sandbox.
    pub fn create_template(
        &self,
        source: &str,
        name: Option<&str>,
    ) -> Result<TemplateRef<'_>, Error> {
        self.env.create_template_named(source, name)
    }
}

impl SandboxRuntime for Sandbox {
    fn render(&self, name: &str, context: &Array) -> Result<String, Error> {
        Sandbox::render(self, name, context)
    }
}
