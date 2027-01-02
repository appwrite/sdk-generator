//! The compile-time checks of `EnumFunction` and `EnumCasesFunction` (a constant enum name is
//! resolved when the template is compiled).

use crate::ast::{Attr, Node, NodeKind};
use crate::env::Environment;
use crate::error::Error;
use crate::source::Source;

fn check_call(env: &Environment, node: &Node, source: &Source) -> Result<(), Error> {
    let function = if node.kind() == NodeKind::EnumFunction {
        "enum"
    } else {
        "enum_cases"
    };
    let Some(arguments) = node.node("arguments") else {
        return Ok(());
    };
    let first = arguments.node("enum").or_else(|| arguments.node("0"));
    let Some(first) = first
        .filter(|f| f.kind() == NodeKind::ConstantExpression && arguments.children().len() == 1)
    else {
        return Ok(());
    };
    let fail = |message: String| {
        Error::syntax(message)
            .at_line(node.line())
            .in_source(source)
    };
    let Some(Attr::Str(value)) = first.attr("value") else {
        return Err(fail(format!(
            "The first argument of the \"{function}\" function must be a string."
        )));
    };
    let Some(def) = env.core_config().enums.get(value.trim_start_matches('\\')) else {
        return Err(fail(format!(
            "The first argument of the \"{function}\" function must be the name of an enum, \"{value}\" given."
        )));
    };
    if function == "enum" && def.cases().is_empty() {
        return Err(fail(format!(
            "The first argument of the \"enum\" function must be a non-empty enum, \"{value}\" given."
        )));
    }
    Ok(())
}

pub(crate) fn check(env: &Environment, node: &Node, source: &Source) -> Result<(), Error> {
    if matches!(
        node.kind(),
        NodeKind::EnumFunction | NodeKind::EnumCasesFunction
    ) {
        check_call(env, node, source)?;
    }
    for (_, child) in node.children() {
        check(env, child, source)?;
    }
    Ok(())
}
