use super::TokenParser;
use crate::ast::{Attr, Node, NodeKind, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% autoescape "strategy" %}...{% endautoescape %}`.
pub struct AutoEscapeTokenParser;

impl TokenParser for AutoEscapeTokenParser {
    fn tag(&self) -> &str {
        "autoescape"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let value = if parser.test(TokenType::BlockEnd, Values::Any) {
            Attr::Str("html".into())
        } else {
            let expression = parser.parse_expression(0)?;
            if expression.kind() != NodeKind::ConstantExpression {
                return Err(parser.error(
                    "An escaping strategy must be a string or false.",
                    parser.current_token().line(),
                ));
            }
            expression.attr("value").cloned().unwrap_or(Attr::Null)
        };
        parser.expect(TokenType::BlockEnd)?;
        let end = |t: &Token| t.test_name("endautoescape");
        parser.push_autoescape_strategy(value.clone());
        let body = parser.subparse(Some(&EndTest::new("autoescape", &end)), true);
        parser.pop_autoescape_strategy();
        let body = body?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(stmt::auto_escape(value, body, lineno))
    }
}
