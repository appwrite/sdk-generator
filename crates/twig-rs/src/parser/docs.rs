//! `Twig\Node\NodeDocumentation`: attaches `{#* ... #}` comments to nodes.

use crate::ast::Node;
use crate::token::Token;

/// `NodeDocumentation::add()`: the documentation of the tokens, then the node's own.
pub(super) fn add(node: &mut Node, tokens: &[&Token]) {
    let mut documentation: Vec<String> = tokens
        .iter()
        .filter_map(|t| t.documentation().map(str::to_owned))
        .collect();
    if let Some(own) = node.documentation() {
        documentation.push(own.to_owned());
    }
    if !documentation.is_empty() {
        node.set_documentation(Some(documentation.join("\n")));
    }
}
