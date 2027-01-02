use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType};

/// `{% deprecated "message" package="x" version="1" %}`.
pub struct DeprecatedTokenParser;

impl TokenParser for DeprecatedTokenParser {
    fn tag(&self) -> &str {
        "deprecated"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let message = parser.parse_expression(0)?;
        let mut node = stmt::deprecated(message, token.line());
        while parser.test(TokenType::Name, crate::token::Values::Any) {
            let option = parser.current_token().str_value().to_owned();
            parser.stream_mut().next()?;
            parser.expect_value(TokenType::Operator, "=")?;
            match option.as_str() {
                "package" | "version" => {
                    let value = parser.parse_expression(0)?;
                    node.set_node(option, value);
                }
                _ => {
                    return Err(parser.error(
                        format!("Unknown \"{option}\" option."),
                        parser.current_token().line(),
                    ));
                }
            }
        }
        parser.expect(TokenType::BlockEnd)?;
        Ok(node)
    }
}
