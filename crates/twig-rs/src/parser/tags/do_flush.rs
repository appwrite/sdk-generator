use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType};

/// `{% do expr %}`.
pub struct DoTokenParser;

impl TokenParser for DoTokenParser {
    fn tag(&self) -> &str {
        "do"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let expression = parser.parse_expression(0)?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::do_node(expression, token.line()))
    }
}

/// `{% flush %}`.
pub struct FlushTokenParser;

impl TokenParser for FlushTokenParser {
    fn tag(&self) -> &str {
        "flush"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::flush(token.line()))
    }
}
