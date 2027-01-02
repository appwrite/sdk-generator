//! `Parser::checkPrecedenceDeprecations()`: warns when the 4.0 precedence
//! changes would alter the meaning of an expression without parentheses.

use super::Parser;
use super::operators::{ExpressionParsers, ParserId};
use crate::ast::{Attr, Node};
use crate::deprecation::Deprecation;
use crate::error::Error;

fn parsed_by(node: &Node) -> Option<usize> {
    match node.attr("_ep") {
        Some(Attr::Int(i)) => usize::try_from(*i).ok(),
        _ => None,
    }
}

fn explicit_parentheses(node: &Node) -> bool {
    node.flag("with_parentheses")
}

/// Marks `expr` with the parser that produced it and reports precedence deprecations.
pub(super) fn check(
    parser: &Parser<'_>,
    parsers: &ExpressionParsers,
    id: ParserId,
    mut expr: Node,
) -> Result<Node, Error> {
    expr.set_attr("_ep", Attr::Int(id as i64));
    let changes = parsers.precedence_changes();
    let Some((_, changers)) = changes.iter().find(|(e, _)| *e == id) else {
        return Ok(expr);
    };
    if explicit_parentheses(&expr) {
        return Ok(expr);
    }
    let Some(current) = parsers.get(id) else {
        return Ok(expr);
    };
    let source = parser.stream().source().name().to_owned();
    let report = |ep: ParserId, line: usize| {
        if let Some(op) = parsers.get(ep)
            && let Some(change) = op.precedence_change()
        {
            parser.deprecate(Deprecation::new(
                change.package.clone(),
                change.version.clone(),
                format!(
                    "As the \"{}\" {} operator will change its precedence in the next major version, add explicit parentheses to avoid behavior change in \"{source}\" at line {line}.",
                    op.name(),
                    op.type_name()
                ),
            ));
        }
    };
    if current.type_name() == "prefix"
        && let Some(node) = expr.node("node")
    {
        for (between, changers_of) in changes {
            if !changers_of.contains(&id) {
                continue;
            }
            if parsed_by(node) == Some(*between) {
                report(id, node.line());
            }
        }
    }
    for &changer in changers {
        for (_, child) in expr.children() {
            if parsed_by(child) == Some(changer) && !explicit_parentheses(child) {
                report(changer, child.line());
            }
        }
    }
    Ok(expr)
}
