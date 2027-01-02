use super::{TokenParser, is_tag};
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};

/// `{% if %}...{% elseif %}...{% else %}...{% endif %}`.
pub struct IfTokenParser;

impl TokenParser for IfTokenParser {
    fn tag(&self) -> &str {
        "if"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let condition = parser.parse_expression(0)?;
        parser.expect(TokenType::BlockEnd)?;
        let fork = |t: &Token| is_tag(t, &["elseif", "else", "endif"]);
        let end = |t: &Token| is_tag(t, &["endif"]);
        let body = parser.subparse(Some(&EndTest::new("if", &fork)), false)?;
        let mut tests = vec![condition, body];
        let mut otherwise = None;
        let mut done = false;
        while !done {
            let next = parser.stream_mut().next()?;
            match next.str_value() {
                "else" => {
                    parser.expect(TokenType::BlockEnd)?;
                    otherwise = Some(parser.subparse(Some(&EndTest::new("if", &end)), false)?);
                }
                "elseif" => {
                    let condition = parser.parse_expression(0)?;
                    parser.expect(TokenType::BlockEnd)?;
                    let body = parser.subparse(Some(&EndTest::new("if", &fork)), false)?;
                    tests.push(condition);
                    tests.push(body);
                }
                "endif" => done = true,
                _ => {
                    return Err(parser.error(
                        format!(
                            "Unexpected end of template. Twig was looking for the following tags \"else\", \"elseif\", or \"endif\" to close the \"if\" block started at line {lineno})."
                        ),
                        parser.current_token().line(),
                    ));
                }
            }
        }
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::if_node(expr::nodes(tests, 0), otherwise, lineno))
    }
}
