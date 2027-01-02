//! Call argument parsing (`ArgumentsTrait`).

use crate::ast::{Attr, Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{TokenType, Values};

/// `parseNamedArguments()`: positional arguments get numeric keys, named ones their name.
pub fn parse_named_arguments(
    parser: &mut Parser<'_>,
    parse_open_parenthesis: bool,
) -> Result<Node, Error> {
    let mut args: Vec<(String, Node)> = Vec::new();
    if parse_open_parenthesis {
        parser.expect_msg(
            TokenType::Operator,
            Values::One("("),
            "A list of arguments must begin with an opening parenthesis",
        )?;
    }
    let mut has_spread = false;
    let mut next_index = 0usize;
    while !parser.test(TokenType::Punctuation, Values::One(")")) {
        if !args.is_empty() {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(","),
                "Arguments must be separated by a comma",
            )?;
            if parser.test(TokenType::Punctuation, Values::One(")")) {
                break;
            }
        }
        let mut value;
        if let Some(token) = parser.next_if(TokenType::Operator, Values::One("..."))? {
            value = expr::unary(
                NodeKind::SpreadUnary,
                parser.parse_expression(0)?,
                token.line(),
            );
            has_spread = true;
        } else {
            value = parser.parse_expression(0)?;
            if has_spread {
                return Err(parser.error(
                    "Normal arguments must be placed before argument unpacking.",
                    parser.current_token().line(),
                ));
            }
        }
        let mut name: Option<String> = None;
        if value.kind() == NodeKind::SetBinary {
            name = value
                .node("left")
                .and_then(|l| l.name_attr())
                .map(str::to_owned);
            value = value.remove_node("right").unwrap_or_default();
        } else if let Some(token) = match parser.next_if(TokenType::Operator, Values::One("="))? {
            Some(t) => Some(t),
            None => parser.next_if(TokenType::Punctuation, Values::One(":"))?,
        } {
            if !value.kind().is_name() {
                return Err(parser.error(
                    format!(
                        "A parameter name must be a string, \"{}\" given.",
                        expr::php_class(value.kind())
                    ),
                    token.line(),
                ));
            }
            name = value.name_attr().map(str::to_owned);
            value = parser.parse_expression(0)?;
        }
        match name {
            None => {
                args.push((next_index.to_string(), value));
                next_index += 1;
            }
            Some(n) => match args.iter_mut().find(|(k, _)| *k == n) {
                Some(slot) => slot.1 = value,
                None => args.push((n, value)),
            },
        }
    }
    parser.expect_msg(
        TokenType::Punctuation,
        Values::One(")"),
        "A list of arguments must be closed by a parenthesis",
    )?;
    Ok(Node::new(NodeKind::Nodes, args, vec![], 0))
}

/// `parseCallableArguments()`: the arguments as an `ArrayExpression`.
pub fn parse_callable_arguments(
    parser: &mut Parser<'_>,
    line: usize,
    parse_open_parenthesis: bool,
    preserve_names: bool,
) -> Result<Node, Error> {
    let mut arguments = expr::array_expression(line);
    let named = parse_named_arguments(parser, parse_open_parenthesis)?;
    for (key, node) in named.into_children() {
        let is_int = !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit());
        let key_node = if is_int || !preserve_names {
            expr::local_variable(Some(&key), line)?
        } else {
            expr::constant(Attr::Str(key), line)
        };
        expr::array_add_element(&mut arguments, node, Some(key_node));
    }
    Ok(arguments)
}
