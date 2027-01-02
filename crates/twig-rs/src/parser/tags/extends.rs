use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType};

/// `{% extends expr %}`.
pub struct ExtendsTokenParser;

impl TokenParser for ExtendsTokenParser {
    fn tag(&self) -> &str {
        "extends"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let parent = parser.parse_expression(0)?;
        parser.set_parent(parent, false)?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::config(token.line()))
    }
}
