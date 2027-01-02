use super::{TokenParser, is_tag, parse_assignment_expression};
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType};

/// `{% for key, value in seq %}...{% else %}...{% endfor %}`.
pub struct ForTokenParser;

impl TokenParser for ForTokenParser {
    fn tag(&self) -> &str {
        "for"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let targets = parse_assignment_expression(parser)?;
        parser.expect_value(TokenType::Operator, "in")?;
        let seq = parser.parse_expression(0)?;
        parser.expect(TokenType::BlockEnd)?;
        let fork = |t: &Token| is_tag(t, &["else", "endfor"]);
        let end = |t: &Token| is_tag(t, &["endfor"]);
        let body = parser.subparse(Some(&EndTest::new("for", &fork)), false)?;
        let otherwise = if parser.stream_mut().next()?.str_value() == "else" {
            let else_line = parser.current_token().line();
            parser.expect(TokenType::BlockEnd)?;
            let else_body = parser.subparse(Some(&EndTest::new("for", &end)), true)?;
            Some(stmt::for_else(else_body, else_line))
        } else {
            None
        };
        parser.expect(TokenType::BlockEnd)?;
        let mut targets = targets.into_children().into_iter().map(|(_, n)| n);
        let first = targets.next().unwrap_or_default();
        let (key_target, value_target) = match targets.next() {
            Some(second) => (first, second),
            None => (expr::assign_context_variable("_key", lineno)?, first),
        };
        Ok(stmt::for_node(
            key_target,
            value_target,
            seq,
            body,
            otherwise,
            lineno,
        ))
    }
}
