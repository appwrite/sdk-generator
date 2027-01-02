use super::{TokenParser, is_tag};
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser};
use crate::token::{Token, TokenType, Values};

/// `{% block name %}...{% endblock %}` and the `{% block name expr %}` shortcut.
pub struct BlockTokenParser;

impl TokenParser for BlockTokenParser {
    fn tag(&self) -> &str {
        "block"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let name = parser.expect(TokenType::Name)?.str_value().to_owned();
        parser.set_block(&name, stmt::block(&name, expr::empty_node(0), lineno))?;
        parser.set_block_documentation_target(&name);
        parser.push_local_scope();
        parser.push_block_stack(&name);
        let body = if parser.next_if(TokenType::BlockEnd, Values::Any)?.is_some() {
            let end = |t: &Token| is_tag(t, &["endblock"]);
            let body = parser.subparse(Some(&EndTest::new("block", &end)), true)?;
            if let Some(t) = parser.next_if(TokenType::Name, Values::Any)? {
                let value = t.str_value();
                if value != name {
                    return Err(parser.error(
                        format!("Expected endblock for block \"{name}\" (but \"{value}\" given)."),
                        parser.current_token().line(),
                    ));
                }
            }
            body
        } else {
            expr::nodes(vec![stmt::print(parser.parse_expression(0)?, lineno)], 0)
        };
        parser.expect(TokenType::BlockEnd)?;
        parser.set_block_body(&name, body);
        parser.pop_block_stack();
        parser.pop_local_scope();
        Ok(stmt::block_reference(&name, lineno))
    }
}
