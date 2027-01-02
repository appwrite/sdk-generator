//! The assignment operator `=` inside expressions (`AssignmentExpressionParser`).

use super::{Associativity, InfixParser};
use crate::ast::{Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::Token;

/// `a = b`, including sequence and mapping destructuring.
pub struct AssignmentParser {
    name: String,
}

impl AssignmentParser {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
        }
    }
}

impl InfixParser for AssignmentParser {
    fn name(&self) -> &str {
        &self.name
    }

    fn precedence(&self) -> i32 {
        0
    }

    fn associativity(&self) -> Associativity {
        Associativity::Right
    }

    fn description(&self) -> &str {
        "Assignment operator"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        if !left.kind().is_name() && left.kind() != NodeKind::ArrayExpression {
            return Err(parser.error(
                format!(
                    "Cannot assign to \"{}\", only variables can be assigned.",
                    expr::php_class(left.kind())
                ),
                token.line(),
            ));
        }
        let right = parser.parse_expression(0)?;
        if left.kind() != NodeKind::ArrayExpression {
            return expr::binary(NodeKind::SetBinary, left, right, token.line());
        }
        let mut left = left;
        let pairs = expr::array_pairs(&left);
        let is_sequence = expr::array_is_sequence(&left);
        let all_empty = pairs
            .iter()
            .all(|(_, v)| v.kind() == NodeKind::EmptyExpression);
        if pairs.is_empty() || (is_sequence && all_empty) {
            return Err(parser.error(
                "Cannot destructure to an empty list of variables.",
                token.line(),
            ));
        }
        let renames: Vec<(usize, Node)> = pairs
            .iter()
            .enumerate()
            .filter(|(_, (_, v))| v.kind() == NodeKind::ContextVariable)
            .map(|(i, (_, v))| {
                expr::assign_context_variable(v.name_attr().unwrap_or_default(), v.line())
                    .map(|n| (i, n))
            })
            .collect::<Result<_, _>>()?;
        for (i, node) in renames {
            left.set_node((2 * i + 1).to_string(), node);
        }
        let kind = if is_sequence {
            NodeKind::SequenceDestructuringSetBinary
        } else {
            NodeKind::ObjectDestructuringSetBinary
        };
        expr::binary(kind, left, right, token.line())
    }
}
