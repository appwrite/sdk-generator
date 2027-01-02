//! Binary operators (`BinaryOperatorExpressionParser`).

use super::{Associativity, InfixParser, PrecedenceChange};
use crate::ast::{Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::Token;

/// An infix operator producing `kind`.
pub struct BinaryOperatorParser {
    kind: NodeKind,
    name: String,
    precedence: i32,
    associativity: Associativity,
    change: Option<PrecedenceChange>,
    description: String,
    aliases: Vec<String>,
}

impl BinaryOperatorParser {
    pub fn new(kind: NodeKind, name: &str, precedence: i32) -> Self {
        Self {
            kind,
            name: name.to_owned(),
            precedence,
            associativity: Associativity::Left,
            change: None,
            description: String::new(),
            aliases: Vec::new(),
        }
    }

    pub fn right(mut self) -> Self {
        self.associativity = Associativity::Right;
        self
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

    pub(super) fn right_precedence(&self) -> i32 {
        match self.associativity {
            Associativity::Left => self.precedence + 1,
            Associativity::Right => self.precedence,
        }
    }
}

impl InfixParser for BinaryOperatorParser {
    fn name(&self) -> &str {
        &self.name
    }

    fn aliases(&self) -> Vec<String> {
        self.aliases.clone()
    }

    fn precedence(&self) -> i32 {
        self.precedence
    }

    fn associativity(&self) -> Associativity {
        self.associativity
    }

    fn precedence_change(&self) -> Option<PrecedenceChange> {
        self.change.clone()
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        let right = parser.parse_expression(self.right_precedence())?;
        expr::binary(self.kind, left, right, token.line())
    }
}
