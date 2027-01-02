use super::TokenParser;
use crate::ast::{Attr, LINE_UNKNOWN, Node, NodeKind, expr, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

/// `{% use "template" with block as alias %}`.
pub struct UseTokenParser;

impl TokenParser for UseTokenParser {
    fn tag(&self) -> &str {
        "use"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let template = parser.parse_expression(0)?;
        if template.kind() != NodeKind::ConstantExpression {
            return Err(parser.error(
                "The template references in a \"use\" statement must be a string.",
                parser.current_token().line(),
            ));
        }
        let mut targets: Vec<(String, Node)> = Vec::new();
        if parser.next_if_name("with")?.is_some() {
            loop {
                let name = parser.expect(TokenType::Name)?.str_value().to_owned();
                let mut alias = name.clone();
                if parser.next_if_name("as")?.is_some() {
                    alias = parser.expect(TokenType::Name)?.str_value().to_owned();
                }
                let value = expr::constant(Attr::Str(alias), LINE_UNKNOWN);
                match targets.iter_mut().find(|(k, _)| *k == name) {
                    Some(slot) => slot.1 = value,
                    None => targets.push((name, value)),
                }
                if parser
                    .next_if(TokenType::Punctuation, Values::One(","))?
                    .is_none()
                {
                    break;
                }
            }
        }
        parser.expect(TokenType::BlockEnd)?;
        let targets = Node::new(NodeKind::Nodes, targets, vec![], 0);
        let node = Node::new(
            NodeKind::Nodes,
            vec![("template".into(), template), ("targets".into(), targets)],
            vec![],
            0,
        );
        parser.add_trait(node);
        Ok(stmt::config(token.line()))
    }
}
