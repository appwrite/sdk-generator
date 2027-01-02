//! Unary operators (`UnaryOperatorExpressionParser`) and the spread operator.

use super::{PrecedenceChange, PrefixParser};
use crate::ast::{Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::Token;

/// A prefix operator producing `kind` (`not`, `-`, `+`).
pub struct UnaryOperatorParser {
    kind: NodeKind,
    name: String,
    precedence: i32,
    change: Option<PrecedenceChange>,
    description: String,
    aliases: Vec<String>,
    operand_precedence: Option<i32>,
}

impl UnaryOperatorParser {
    pub fn new(kind: NodeKind, name: &str, precedence: i32) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            precedence,
            change: None,
            description: String::new(),
            aliases: Vec::new(),
            operand_precedence: None,
        }
    }

    pub fn precedence_change(mut self, change: PrecedenceChange) -> Self {
        self.change = Some(change);
        self
    }

    pub fn description(mut self, description: &str) -> Self {
        self.description = description.to_owned();
        self
    }

    pub fn aliases(mut self, aliases: &[&str]) -> Self {
        self.aliases = aliases.iter().map(|a| (*a).to_owned()).collect();
        self
    }

    pub fn operand_precedence(mut self, precedence: i32) -> Self {
        self.operand_precedence = Some(precedence);
        self
    }
}

impl PrefixParser for UnaryOperatorParser {
    fn name(&self) -> &str {
        &self.name
    }

    fn aliases(&self) -> Vec<String> {
        self.aliases.clone()
    }

    fn precedence(&self) -> i32 {
        self.precedence
    }

    fn precedence_change(&self) -> Option<PrecedenceChange> {
        self.change.clone()
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let operand =
            parser.parse_expression(self.operand_precedence.unwrap_or(self.precedence))?;
        Ok(expr::unary(self.kind, operand, token.line()))
    }
}

/// `...`: only valid inside sequences, mappings and call arguments, which parse it themselves.
pub struct SpreadParser;

impl PrefixParser for SpreadParser {
    fn name(&self) -> &str {
        "..."
    }

    fn precedence(&self) -> i32 {
        512
    }

    fn description(&self) -> &str {
        "Spread operator"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        Err(parser.error(
            "The spread operator can only be used on sequence elements, mapping elements, and call arguments.",
            token.line(),
        ))
    }
}
