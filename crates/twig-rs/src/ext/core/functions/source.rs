use super::super::util::text;
use crate::error::ErrorKind;
use crate::runtime::{Natives, Params};
use crate::value::{Value, php};

pub(super) fn register(n: &mut Natives) {
    n.function(
        "source",
        Params::new().req("name").opt("ignore_missing", false),
        |c, a| {
            let requested = text(c, &a[0])?;
            let name = c
                .interp
                .environment()
                .resolve_template_name(c.scope.tpl.name(), &requested)
                .map_err(|e| e.in_source(&c.scope.tpl.source).at_line(c.line))?
                .into_owned();
            match c.interp.environment().template_source(&name) {
                Ok(code) => Ok(Value::from(code)),
                Err(e) if e.kind() == ErrorKind::Loader && php::truthy(&a[1]) => Ok(Value::str("")),
                Err(e) => Err(e),
            }
        },
    );
}
