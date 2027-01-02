use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% with vars [only] %}...{% endwith %}`.
pub struct WithTokenParser;

impl TokenParser for WithTokenParser {
    fn tag(&self) -> &str {
        "with"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let mut variables = None;
        let mut only = false;
        if !parser.test(TokenType::BlockEnd, Values::Any) {
            variables = Some(parser.parse_expression(0)?);
            only = parser.next_if_name("only")?.is_some();
        }
        parser.expect(TokenType::BlockEnd)?;
        let end = |t: &Token| t.test_name("endwith");
        let body = parser.subparse(Some(&EndTest::new("with", &end)), true)?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::with(body, variables, only, token.line()))
    }
}
