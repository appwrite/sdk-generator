use super::TokenParser;
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% apply filter %}...{% endapply %}`.
pub struct ApplyTokenParser;

impl TokenParser for ApplyTokenParser {
    fn tag(&self) -> &str {
        "apply"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let reference = expr::local_variable(None, lineno)?;
        let mut filter = reference.clone();
        let Some((_, op)) = parser.environment().expression_parsers().infix("|") else {
            return Err(parser.error("The filter operator \"|\" is not registered.", lineno));
        };
        loop {
            let current = parser.current_token().clone();
            filter = op.parse(parser, filter, current)?;
            if !parser.test(TokenType::Operator, Values::One("|")) {
                break;
            }
            parser.stream_mut().next()?;
        }
        parser.expect(TokenType::BlockEnd)?;
        let end = |t: &Token| t.test_name("endapply");
        let body = parser.subparse(Some(&EndTest::new("apply", &end)), true)?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(expr::nodes(
            vec![
                stmt::set(true, reference, body, lineno),
                stmt::print(filter, lineno),
            ],
            lineno,
        ))
    }
}
