//! Expression parsers: the operators of the Pratt parser.
//!
//! Operators are registered by extensions as [`PrefixParser`] or
//! [`InfixParser`] objects (`Twig\ExpressionParser\*`). The core operators
//! live in the sibling modules and are registered by `ext::core`.

mod registry;

pub mod arguments;
pub mod arrow;
pub mod assignment;
pub mod binary;
pub mod bracket;
pub mod call;
pub mod dot;
pub mod grouping;
pub mod is_test;
pub mod literal;
pub mod ternary;
pub mod unary;

pub use registry::{ExpressionParsers, ParserId};

use crate::ast::Node;
use crate::error::Error;
use crate::parser::Parser;
use crate::token::Token;
use std::sync::Arc;

/// `InfixAssociativity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Associativity {
    Left,
    Right,
}

/// `PrecedenceChange`: the precedence an operator gets in the next major version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrecedenceChange {
    pub package: String,
    pub version: String,
    pub new_precedence: i32,
}

impl PrecedenceChange {
    pub fn new(package: &str, version: &str, new_precedence: i32) -> Self {
        Self {
            package: package.to_owned(),
            version: version.to_owned(),
            new_precedence,
        }
    }
}

/// A prefix (unary or primary) expression parser.
pub trait PrefixParser: Send + Sync {
    fn name(&self) -> &str;

    fn aliases(&self) -> Vec<String> {
        Vec::new()
    }

    /// The tokens that select this parser (the lexer recognises them as operators).
    fn operator_tokens(&self) -> Vec<String> {
        let mut tokens = vec![self.name().to_owned()];
        tokens.extend(self.aliases());
        tokens
    }

    fn precedence(&self) -> i32;

    fn precedence_change(&self) -> Option<PrecedenceChange> {
        None
    }

    fn description(&self) -> &str {
        ""
    }

    /// The identity of the parser class (PHP `$parser::class`).
    fn class_name(&self) -> &str {
        std::any::type_name_of_val(self)
    }

    /// Parses the operand; `token` was already consumed.
    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error>;
}

/// An infix (binary, ternary, postfix) expression parser.
pub trait InfixParser: Send + Sync {
    fn name(&self) -> &str;

    fn aliases(&self) -> Vec<String> {
        Vec::new()
    }

    fn operator_tokens(&self) -> Vec<String> {
        let mut tokens = vec![self.name().to_owned()];
        tokens.extend(self.aliases());
        tokens
    }

    fn precedence(&self) -> i32;

    fn associativity(&self) -> Associativity {
        Associativity::Left
    }

    fn precedence_change(&self) -> Option<PrecedenceChange> {
        None
    }

    fn description(&self) -> &str {
        ""
    }

    fn class_name(&self) -> &str {
        std::any::type_name_of_val(self)
    }

    /// Parses the right-hand side; `token` was already consumed.
    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error>;
}

/// An operator contributed by an extension.
#[derive(Clone)]
pub enum ExpressionParser {
    Prefix(Arc<dyn PrefixParser>),
    Infix(Arc<dyn InfixParser>),
}

impl ExpressionParser {
    pub fn prefix(parser: impl PrefixParser + 'static) -> Self {
        ExpressionParser::Prefix(Arc::new(parser))
    }

    pub fn infix(parser: impl InfixParser + 'static) -> Self {
        ExpressionParser::Infix(Arc::new(parser))
    }

    pub fn name(&self) -> &str {
        match self {
            ExpressionParser::Prefix(p) => p.name(),
            ExpressionParser::Infix(p) => p.name(),
        }
    }

    pub fn precedence(&self) -> i32 {
        match self {
            ExpressionParser::Prefix(p) => p.precedence(),
            ExpressionParser::Infix(p) => p.precedence(),
        }
    }

    pub fn operator_tokens(&self) -> Vec<String> {
        match self {
            ExpressionParser::Prefix(p) => p.operator_tokens(),
            ExpressionParser::Infix(p) => p.operator_tokens(),
        }
    }

    pub fn precedence_change(&self) -> Option<PrecedenceChange> {
        match self {
            ExpressionParser::Prefix(p) => p.precedence_change(),
            ExpressionParser::Infix(p) => p.precedence_change(),
        }
    }

    pub fn class_name(&self) -> &str {
        match self {
            ExpressionParser::Prefix(p) => p.class_name(),
            ExpressionParser::Infix(p) => p.class_name(),
        }
    }

    /// `"prefix"` or `"infix"` (`ExpressionParserType`).
    pub fn type_name(&self) -> &'static str {
        match self {
            ExpressionParser::Prefix(_) => "prefix",
            ExpressionParser::Infix(_) => "infix",
        }
    }
}
