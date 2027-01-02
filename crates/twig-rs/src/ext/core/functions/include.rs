use crate::error::Error;
use crate::runtime::{Natives, Params};
use crate::value::{Array, Value, php};

fn mapping(c: &crate::runtime::Call<'_, '_>, v: &Value) -> Result<Array, Error> {
    match v {
        Value::Array(a) => Ok((**a).clone()),
        other => Err(c.error(format!(
            "An exception has been thrown during the rendering of a template (\"array_merge(): Argument #2 must be of type array, {} given\").",
            other.type_name()
        ))),
    }
}

/// `include(template, variables = {}, with_context = true, ignore_missing = false, sandboxed = false)`.
pub(super) fn register(n: &mut Natives) {
    n.function(
        "include",
        Params::new()
            .req("template")
            .opt("variables", Value::array(Array::new()))
            .opt("with_context", true)
            .opt("ignore_missing", false)
            // `null` marks "argument not passed" (PHP: `func_num_args() < 7`).
            .opt("sandboxed", Value::Null),
        |c, a| {
            let given = !a[4].is_null();
            let sandboxed = php::truthy(&a[4]);
            if given {
                let msg = if sandboxed {
                    "The \"sandboxed\" argument of the \"include\" function is deprecated, use the \"render_sandboxed\" function to render untrusted templates instead."
                } else {
                    "The \"sandboxed\" argument of the \"include\" function is deprecated, remove the argument as \"false\" has no effect."
                };
                c.interp
                    .deprecations
                    .push(crate::deprecation::Deprecation::twig("3.29", msg));
            }
            let (with_context, ignore) = (php::truthy(&a[2]), php::truthy(&a[3]));
            let before = c.interp.sandboxed;
            c.interp.sandboxed |= sandboxed;
            let result = render(c, &a[0], &a[1], with_context, ignore);
            c.interp.sandboxed = before;
            result
        },
    );
    n.function(
        "include_only",
        Params::new()
            .req("template")
            .opt("variables", Value::array(Array::new()))
            .opt("ignore_missing", false),
        |c, a| render(c, &a[0], &a[1], false, php::truthy(&a[2])),
    );
}

fn render(
    c: &mut crate::runtime::Call<'_, '_>,
    template: &Value,
    variables: &Value,
    with_context: bool,
    ignore_missing: bool,
) -> Result<Value, Error> {
    let vars = mapping(c, variables)?;
    let line = c.line;
    let scope = &mut *c.scope;
    let ((), out) = c.interp.capture(|i| {
        i.include_into_output(
            template,
            Some(std::sync::Arc::new(vars)),
            !with_context,
            ignore_missing,
            scope,
            line,
        )
    })?;
    Ok(if out.is_empty() {
        Value::str("")
    } else {
        Value::Markup(std::sync::Arc::new(crate::value::Markup::new(out)))
    })
}
