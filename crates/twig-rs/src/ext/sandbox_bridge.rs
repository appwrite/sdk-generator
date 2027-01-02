//! `Twig\Extension\SandboxBridgeExtension`: the `render_sandboxed()` function.

use crate::ast::NodeKind;
use crate::env::{Extension, Function};
use crate::error::Error;
use crate::runtime::{Natives, Params};
use crate::value::{Array, Value};
use std::sync::Arc;

#[derive(Debug, Default, Clone)]
/// `Twig\Extension\SandboxBridgeExtension`: adds `render_sandboxed()` backed by a dedicated sandbox runtime.
pub struct SandboxBridgeExtension;

impl Extension for SandboxBridgeExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\SandboxBridgeExtension"
    }

    fn functions(&self) -> Vec<Function> {
        vec![
            Function::new("render_sandboxed")
                .node_class(NodeKind::RenderSandboxedFunction)
                .is_safe_callback(Arc::new(crate::runtime::render_sandboxed::safe_strategies)),
        ]
    }

    fn register_natives(&self, natives: &mut Natives) {
        natives.function(
            "render_sandboxed",
            Params::new().req("name").opt("context", Value::array(Array::new())),
            |c, a| {
                let name = crate::value::php::to_php_string(&c.interp.environment_access(), &a[0])
                    .map_err(Error::from)?;
                let Value::Array(context) = &a[1] else {
                    return Err(c.error(format!(
                        "An exception has been thrown during the rendering of a template (\"Twig\\Runtime\\SandboxBridgeRuntime::render(): Argument #2 ($context) must be of type array, {} given\").",
                        a[1].type_name()
                    )));
                };
                let Some(runtime) = c.interp.environment().sandbox_runtime() else {
                    return Err(c.error(
                        "Unable to load the \"Twig\\Runtime\\SandboxBridgeRuntime\" runtime.",
                    ));
                };
                let out = runtime.render(&name, context)?;
                // the result is a plain string; the escaper treats it as safe for the declared strategy
                Ok(Value::from(out))
            },
        );
    }
}
