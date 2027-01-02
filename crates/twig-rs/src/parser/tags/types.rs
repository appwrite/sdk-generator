use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::{Parser, docs};
use crate::token::{Token, TokenType, Values};

/// `{% types {name: 'type', other?: 'type'} %}`.
pub struct TypesTokenParser;

impl TokenParser for TypesTokenParser {
    fn tag(&self) -> &str {
        "types"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let (types, nodes) = parse_simple_mapping(parser)?;
        parser.expect(TokenType::BlockEnd)?;
        let mut node = stmt::types(&types, token.line());
        for (name, type_node) in nodes {
            node.set_node(name, type_node);
        }
        Ok(node)
    }
}

type Mapping = (Vec<(String, String, bool)>, Vec<(String, Node)>);

fn parse_simple_mapping(parser: &mut Parser<'_>) -> Result<Mapping, Error> {
    let enclosed = parser
        .next_if(TokenType::Punctuation, Values::One("{"))?
        .is_some();
    let mut types: Vec<(String, String, bool)> = Vec::new();
    let mut nodes: Vec<(String, Node)> = Vec::new();
    let mut first = true;
    let at_end = |p: &Parser<'_>| {
        p.test(TokenType::Punctuation, Values::One("}")) || p.test(TokenType::BlockEnd, Values::Any)
    };
    while !at_end(parser) {
        if !first {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(","),
                "A type string must be followed by a comma",
            )?;
            if at_end(parser) {
                break;
            }
        }
        first = false;
        let name_token = parser.expect(TokenType::Name)?;
        let optional = if parser
            .next_if(TokenType::Operator, Values::One("?:"))?
            .is_some()
        {
            true
        } else {
            let optional = parser
                .next_if(TokenType::Operator, Values::One("?"))?
                .is_some();
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(":"),
                "A type name must be followed by a colon (:)",
            )?;
            optional
        };
        let value_token = parser.expect(TokenType::String)?;
        let name = name_token.str_value().to_owned();
        let ty = value_token.str_value().to_owned();
        match types.iter_mut().find(|(n, _, _)| *n == name) {
            Some(slot) => *slot = (name.clone(), ty.clone(), optional),
            None => types.push((name.clone(), ty.clone(), optional)),
        }
        let mut node = stmt::type_node(&name, &ty, optional, name_token.line());
        docs::add(&mut node, &[&name_token]);
        match nodes.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = node,
            None => nodes.push((name, node)),
        }
    }
    if enclosed {
        parser.expect_msg(
            TokenType::Punctuation,
            Values::One("}"),
            "An opened mapping is not properly closed",
        )?;
    }
    Ok((types, nodes))
}
