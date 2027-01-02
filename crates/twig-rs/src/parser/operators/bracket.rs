//! Array access and slices: `a[b]`, `a[1:2]` (`SquareBracketExpressionParser`).

use super::InfixParser;
use crate::ast::calls::{filter_expression, get_attr};
use crate::ast::{Node, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

pub struct SquareBracketParser;

impl InfixParser for SquareBracketParser {
    fn name(&self) -> &str {
        "["
    }

    fn precedence(&self) -> i32 {
        512
    }

    fn description(&self) -> &str {
        "Array access"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let arguments = expr::array_expression(lineno);
        let mut slice = false;
        let attribute = if parser.test(TokenType::Punctuation, Values::One(":")) {
            slice = true;
            expr::constant(crate::ast::Attr::Int(0), token.line())
        } else {
            parser.parse_expression(0)?
        };
        if parser
            .next_if(TokenType::Punctuation, Values::One(":"))?
            .is_some()
        {
            slice = true;
        }
        if slice {
            let length = if parser.test(TokenType::Punctuation, Values::One("]")) {
                expr::constant_null(token.line())
            } else {
                parser.parse_expression(0)?
            };
            let filter = parser.get_filter("slice", token.line())?;
            let arguments = expr::nodes(vec![attribute, length], 0);
            let node =
                filter_expression(filter.node_kind(), left, filter, arguments, token.line())?;
            parser.expect_value(TokenType::Punctuation, "]")?;
            return Ok(node);
        }
        parser.expect_value(TokenType::Punctuation, "]")?;
        Ok(get_attr(
            left,
            attribute,
            Some(arguments),
            expr::ARRAY_CALL,
            lineno,
            false,
        ))
    }
}
