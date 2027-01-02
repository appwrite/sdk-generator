//! Parenthesised expressions and arrow function parameter lists (`GroupingExpressionParser`).

use super::PrefixParser;
use crate::ast::{Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

pub struct GroupingParser;

fn to_assign_context_variable(parser: &Parser<'_>, node: &Node) -> Result<Node, Error> {
    if !node.kind().is_name() {
        let _ = parser;
        return Err(Error::syntax("A list must only contain variables.").at_line(node.line()));
    }
    if node.kind() == NodeKind::AssignContextVariable {
        return Ok(node.clone());
    }
    expr::assign_context_variable(node.name_attr().unwrap_or_default(), node.line())
}

impl PrefixParser for GroupingParser {
    fn name(&self) -> &str {
        "("
    }

    fn precedence(&self) -> i32 {
        0
    }

    fn description(&self) -> &str {
        "Explicit group expression (a)"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let inner = parser.parse_expression(self.precedence())?;
        if parser
            .next_if(TokenType::Punctuation, Values::One(")"))?
            .is_some()
        {
            if !parser.test(TokenType::Operator, Values::One("=>")) {
                return Ok(Parser::set_explicit_parentheses(inner));
            }
            let item = to_assign_context_variable(parser, &inner)?;
            return Ok(expr::list_expression(vec![item], token.line()));
        }
        if !parser.test(TokenType::Punctuation, Values::One(",")) {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(")"),
                "An opened parenthesis is not properly closed",
            )?;
        }
        let mut names = vec![inner];
        loop {
            if parser
                .next_if(TokenType::Punctuation, Values::One(")"))?
                .is_some()
            {
                break;
            }
            parser.expect_value(TokenType::Punctuation, ",")?;
            let name = parser.expect(TokenType::Name)?;
            names.push(expr::context_variable(name.str_value(), name.line()));
        }
        if !parser.test(TokenType::Operator, Values::One("=>")) {
            return Err(parser.error(
                "A list of variables must be followed by an arrow.",
                parser.current_token().line(),
            ));
        }
        let items = names
            .iter()
            .map(|n| to_assign_context_variable(parser, n))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(expr::list_expression(items, token.line()))
    }
}
