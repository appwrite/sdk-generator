//! `Twig\Extension\StringLoaderExtension`: `template_from_string()`.

use crate::env::{Extension, Function};
use crate::error::Error;
use crate::runtime::{Natives, Params, TemplateObject};
use crate::value::{Value, php};

#[derive(Debug, Default, Clone)]
/// `Twig\Extension\StringLoaderExtension`: adds `template_from_string()`.
pub struct StringLoaderExtension;

impl Extension for StringLoaderExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\StringLoaderExtension"
    }

    fn register_natives(&self, natives: &mut Natives) {
        // `templateFromString(Environment $env, string|\Stringable $template, ?string $name = null)`
        natives.function(
            "template_from_string",
            Params::new().req("template").opt("name", Value::Null),
            |c, a| {
                let code = php::to_php_string(&c.interp.environment_access(), &a[0])
                    .map_err(Error::from)?;
                let name = match &a[1] {
                    Value::Null => None,
                    v => Some(
                        php::to_php_string(&c.interp.environment_access(), v)
                            .map_err(Error::from)?,
                    ),
                };
                let tpl = c
                    .interp
                    .environment()
                    .create_template_arc(&code, name.as_deref())?;
                Ok(TemplateObject::value(tpl))
            },
        );
    }

    fn functions(&self) -> Vec<Function> {
        vec![Function::new("template_from_string").needs_environment()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_template_from_string() {
        let functions = StringLoaderExtension.functions();
        assert_eq!(functions.len(), 1);
        assert_eq!(functions[0].name(), "template_from_string");
        assert!(functions[0].requires_environment());
        assert!(!functions[0].requires_context());
    }
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn extension_name_is_the_php_class() {
        assert_eq!(
            StringLoaderExtension.name(),
            "Twig\\Extension\\StringLoaderExtension"
        );
    }
}
