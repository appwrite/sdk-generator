use super::{TokenParser, parse_assignment_expression};
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% set a, b = 1, 2 %}` and `{% set a %}...{% endset %}`.
pub struct SetTokenParser;

impl TokenParser for SetTokenParser {
    fn tag(&self) -> &str {
        "set"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let names = parse_assignment_expression(parser)?;
        let mut capture = false;
        let values;
        if parser
            .next_if(TokenType::Operator, Values::One("="))?
            .is_some()
        {
            values = parse_multitarget_expression(parser)?;
            parser.expect(TokenType::BlockEnd)?;
            if names.len() != values.len() {
                return Err(parser.error(
                    "When using set, you must have the same number of variables and assignments.",
                    parser.current_token().line(),
                ));
            }
        } else {
            capture = true;
            if names.len() > 1 {
                return Err(parser.error(
                    "When using set with a block, you cannot have a multi-target.",
                    parser.current_token().line(),
                ));
            }
            parser.expect(TokenType::BlockEnd)?;
            let end = |t: &Token| t.test_name("endset");
            values = parser.subparse(Some(&EndTest::new("set", &end)), true)?;
            parser.expect(TokenType::BlockEnd)?;
        }
        Ok(stmt::set(capture, names, values, lineno))
    }
}

fn parse_multitarget_expression(parser: &mut Parser<'_>) -> Result<Node, Error> {
    let mut targets = Vec::new();
    loop {
        targets.push(parser.parse_expression(0)?);
        if parser
            .next_if(TokenType::Punctuation, Values::One(","))?
            .is_none()
        {
            break;
        }
    }
    Ok(expr::nodes(targets, 0))
}
