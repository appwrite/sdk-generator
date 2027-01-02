use super::TokenParser;
use crate::ast::{Node, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType};

/// `{% include expr [ignore missing] [with vars] [only] %}`.
pub struct IncludeTokenParser;

/// The optional `ignore missing`, `with`, `only` suffix shared by `include` and `embed`.
pub(crate) fn parse_include_arguments(
    parser: &mut Parser<'_>,
) -> Result<(Option<Node>, bool, bool), Error> {
    let mut ignore_missing = false;
    if parser.next_if_name("ignore")?.is_some() {
        parser.expect_value(TokenType::Name, "missing")?;
        ignore_missing = true;
    }
    let mut variables = None;
    if parser.next_if_name("with")?.is_some() {
        variables = Some(parser.parse_expression(0)?);
    }
    let only = parser.next_if_name("only")?.is_some();
    parser.expect(TokenType::BlockEnd)?;
    Ok((variables, only, ignore_missing))
}

impl TokenParser for IncludeTokenParser {
    fn tag(&self) -> &str {
        "include"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let template = parser.parse_expression(0)?;
        let (variables, only, ignore_missing) = parse_include_arguments(parser)?;
        Ok(stmt::include(
            template,
            variables,
            only,
            ignore_missing,
            token.line(),
        ))
    }
}
