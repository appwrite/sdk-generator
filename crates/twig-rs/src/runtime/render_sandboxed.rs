//! `RenderSandboxedFunction`: the literal `output_strategy` argument.

use crate::ast::{Attr, Node, NodeKind};
use crate::error::Error;
use crate::source::Source;

/// The key of the `output_strategy` argument: position 2 or the name in any spelling.
fn strategy_key(arguments: &Node) -> Option<String> {
    arguments
        .children()
        .iter()
        .find(|(k, _)| k == "2" || k.replace('_', "").to_lowercase() == "outputstrategy")
        .map(|(k, _)| k.clone())
}

fn literal_strategy(arg: &Node) -> Option<String> {
    match (arg.kind(), arg.attr("value")) {
        (NodeKind::ConstantExpression, Some(Attr::Str(s))) if !s.is_empty() && s != "all" => {
            Some(s.clone())
        }
        _ => None,
    }
}

/// `RenderSandboxedFunction::getSafe()`: the strategy the output is safe for.
pub(crate) fn safe_strategies(arguments: &Node) -> Vec<String> {
    strategy_key(arguments)
        .and_then(|k| arguments.node(&k))
        .and_then(literal_strategy)
        .into_iter()
        .collect()
}

/// `compile()`: validates the strategy and removes it from the runtime arguments.
pub(crate) fn finalize(node: &mut Node, source: &Source) -> Result<(), Error> {
    if node.kind() == NodeKind::RenderSandboxedFunction
        && let Some(arguments) = node.node_mut("arguments")
    {
        let Some(key) = strategy_key(arguments) else {
            return Err(Error::syntax(
                "Value for argument \"output_strategy\" is required for function \"render_sandboxed\".",
            )
            .at_line(node.line())
            .in_source(source));
        };
        let line = arguments.node(&key).map_or(0, Node::line);
        if arguments.node(&key).and_then(literal_strategy).is_none() {
            return Err(Error::syntax(
                "The \"output_strategy\" argument of the \"render_sandboxed\" function must be a non-empty literal string other than \"all\".",
            )
            .at_line(line)
            .in_source(source));
        }
        arguments.remove_node(&key);
    }
    for (_, child) in node.children_mut() {
        finalize(child, source)?;
    }
    Ok(())
}
