use super::{TokenParser, is_tag};
use crate::ast::{Node, expr};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% guard function|filter|test name %}...{% else %}...{% endguard %}`.
pub struct GuardTokenParser;

impl TokenParser for GuardTokenParser {
    fn tag(&self) -> &str {
        "guard"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let type_token = parser.expect(TokenType::Name)?;
        let guard_type = type_token.str_value().to_owned();
        if !["function", "filter", "test"].contains(&guard_type.as_str()) {
            return Err(parser.error(
                format!(
                    "Supported guard types are function, filter and test, \"{guard_type}\" given."
                ),
                type_token.line(),
            ));
        }
        let mut name = parser.expect(TokenType::Name)?.str_value().to_owned();
        if guard_type == "test" && parser.test(TokenType::Name, Values::Any) {
            name = format!("{name} {}", parser.current_token().str_value());
            parser.stream_mut().next()?;
        }
        let env = parser.environment();
        let exists = match guard_type.as_str() {
            "function" => env.function(&name).is_some(),
            "filter" => env.filter(&name).is_some(),
            _ => env.test(&name).is_some(),
        };
        parser.expect(TokenType::BlockEnd)?;
        let fork = |t: &Token| is_tag(t, &["else", "endguard"]);
        let end = |t: &Token| is_tag(t, &["endguard"]);
        let body = if exists {
            parser.subparse(Some(&EndTest::new("guard", &fork)), false)?
        } else {
            parser.subparse_ignore_unknown_callables(&EndTest::new("guard", &fork), false)?;
            expr::empty_node(0)
        };
        let mut otherwise = expr::empty_node(0);
        if parser.stream_mut().next()?.str_value() == "else" {
            parser.expect(TokenType::BlockEnd)?;
            if exists {
                parser.subparse_ignore_unknown_callables(&EndTest::new("guard", &end), true)?;
            } else {
                otherwise = parser.subparse(Some(&EndTest::new("guard", &end)), true)?;
            }
        }
        parser.expect(TokenType::BlockEnd)?;
        Ok(expr::nodes(
            vec![if exists { body } else { otherwise }],
            token.line(),
        ))
    }
}
