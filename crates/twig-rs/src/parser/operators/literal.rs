//! Literals: names, numbers, strings with interpolation, sequences and mappings
//! (`LiteralExpressionParser`).

use super::PrefixParser;
use super::dot::token_value_attr;
use crate::ast::{Attr, Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::parser::util::is_name;
use crate::token::{Token, TokenType, Values};

pub struct LiteralParser;

impl PrefixParser for LiteralParser {
    fn name(&self) -> &str {
        "literal"
    }

    fn operator_tokens(&self) -> Vec<String> {
        Vec::new()
    }

    fn description(&self) -> &str {
        "A literal value (boolean, string, number, sequence, mapping, ...)"
    }

    fn precedence(&self) -> i32 {
        0
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        match token.token_type() {
            TokenType::Name => {
                parser.stream_mut().next()?;
                let line = token.line();
                Ok(match token.str_value() {
                    "true" | "TRUE" => expr::constant(Attr::Bool(true), line),
                    "false" | "FALSE" => expr::constant(Attr::Bool(false), line),
                    "none" | "NONE" | "null" | "NULL" => expr::constant_null(line),
                    name => expr::context_variable(name, line),
                })
            }
            TokenType::Number => {
                parser.stream_mut().next()?;
                Ok(expr::constant(
                    token_value_attr(token.value()),
                    token.line(),
                ))
            }
            TokenType::String | TokenType::InterpolationStart => parse_string_expression(parser),
            TokenType::Punctuation | TokenType::Operator => {
                if token.token_type() == TokenType::Punctuation && token.str_value() == "{" {
                    return parse_mapping(parser);
                }
                if token.str_value() == "[" {
                    return parse_sequence(parser);
                }
                if is_name(token.str_value()) {
                    // in this context, string operators are variable names
                    parser.stream_mut().next()?;
                    return Ok(expr::context_variable(token.str_value(), token.line()));
                }
                Err(unexpected(parser, &token))
            }
            _ => Err(unexpected(parser, &token)),
        }
    }
}

fn unexpected(parser: &Parser<'_>, token: &Token) -> Error {
    parser.error(
        format!(
            "Unexpected token \"{}\" of value \"{}\".",
            token.to_english(),
            token.value()
        ),
        token.line(),
    )
}

fn parse_string_expression(parser: &mut Parser<'_>) -> Result<Node, Error> {
    let mut nodes: Vec<Node> = Vec::new();
    // a string cannot be followed by another string in a single expression
    let mut next_can_be_string = true;
    loop {
        if next_can_be_string && let Some(token) = parser.next_if(TokenType::String, Values::Any)? {
            nodes.push(expr::constant(
                token_value_attr(token.value()),
                token.line(),
            ));
            next_can_be_string = false;
        } else if parser
            .next_if(TokenType::InterpolationStart, Values::Any)?
            .is_some()
        {
            nodes.push(parser.parse_expression(0)?);
            parser.expect(TokenType::InterpolationEnd)?;
            next_can_be_string = true;
        } else {
            break;
        }
    }
    let mut iter = nodes.into_iter();
    let mut result = iter.next().unwrap_or_default();
    for node in iter {
        let line = node.line();
        result = expr::binary(NodeKind::ConcatBinary, result, node, line)?;
    }
    Ok(result)
}

fn parse_sequence(parser: &mut Parser<'_>) -> Result<Node, Error> {
    parser.expect_msg(
        TokenType::Operator,
        Values::One("["),
        "A sequence element was expected",
    )?;
    let mut node = expr::array_expression(parser.current_token().line());
    let mut first = true;
    while !parser.test(TokenType::Punctuation, Values::One("]")) {
        if !first {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(","),
                "A sequence element must be followed by a comma",
            )?;
            if parser.test(TokenType::Punctuation, Values::One("]")) {
                break;
            }
        }
        first = false;
        if parser.test(TokenType::Punctuation, Values::One(",")) {
            let line = parser.current_token().line();
            expr::array_add_element(&mut node, expr::empty_expression(line), None);
        } else if let Some(token) = parser.next_if(TokenType::Operator, Values::One("..."))? {
            let value = expr::unary(
                NodeKind::SpreadUnary,
                parser.parse_expression(0)?,
                token.line(),
            );
            expr::array_add_element(&mut node, value, None);
        } else {
            let value = parser.parse_expression(0)?;
            expr::array_add_element(&mut node, value, None);
        }
    }
    parser.expect_msg(
        TokenType::Punctuation,
        Values::One("]"),
        "An opened sequence is not properly closed",
    )?;
    Ok(node)
}

fn parse_mapping(parser: &mut Parser<'_>) -> Result<Node, Error> {
    parser.expect_msg(
        TokenType::Punctuation,
        Values::One("{"),
        "A mapping element was expected",
    )?;
    let mut node = expr::array_expression(parser.current_token().line());
    let mut first = true;
    while !parser.test(TokenType::Punctuation, Values::One("}")) {
        if !first {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(","),
                "A mapping value must be followed by a comma",
            )?;
            if parser.test(TokenType::Punctuation, Values::One("}")) {
                break;
            }
        }
        first = false;
        if let Some(token) = parser.next_if(TokenType::Operator, Values::One("..."))? {
            let value = expr::unary(
                NodeKind::SpreadUnary,
                parser.parse_expression(0)?,
                token.line(),
            );
            expr::array_add_element(&mut node, value, None);
            continue;
        }
        // Mapping key: number, string, name (same as a string) or parenthesised expression.
        let key;
        if let Some(token) = parser.next_if(TokenType::Name, Values::Any)? {
            key = expr::constant(token_value_attr(token.value()), token.line());
            // {a} is a shortcut for {a:a}
            if parser.test(TokenType::Punctuation, Values::OneOf(&[",", "}"])) {
                let value = expr::context_variable(token.str_value(), key.line());
                expr::array_add_element(&mut node, value, Some(key));
                continue;
            }
        } else if let Some(token) = match parser.next_if(TokenType::String, Values::Any)? {
            Some(t) => Some(t),
            None => parser.next_if(TokenType::Number, Values::Any)?,
        } {
            key = expr::constant(token_value_attr(token.value()), token.line());
        } else if parser.test(TokenType::Operator, Values::One("(")) {
            key = parser.parse_expression(0)?;
        } else {
            let current = parser.current_token().clone();
            return Err(parser.error(
                format!(
                    "A mapping key must be a quoted string, a number, a name, or an expression enclosed in parentheses (unexpected token \"{}\" of value \"{}\".",
                    current.to_english(),
                    current.value()
                ),
                current.line(),
            ));
        }
        parser.expect_msg(
            TokenType::Punctuation,
            Values::One(":"),
            "A mapping key must be followed by a colon (:)",
        )?;
        let value = parser.parse_expression(0)?;
        expr::array_add_element(&mut node, value, Some(key));
    }
    parser.expect_msg(
        TokenType::Punctuation,
        Values::One("}"),
        "An opened mapping is not properly closed",
    )?;
    Ok(node)
}
