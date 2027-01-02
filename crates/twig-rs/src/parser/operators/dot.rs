//! Attribute access `a.b`, `a?.b`, `a.(expr)` and macro calls `macros.name()`.

use super::InfixParser;
use super::arguments::parse_callable_arguments;
use crate::ast::calls::{MacroName, get_attr, macro_reference};
use crate::ast::{Attr, Node, NodeKind, expr};
use crate::error::Error;
use crate::parser::Parser;
use crate::parser::util::starts_with_name;
use crate::token::{Token, TokenType, TokenValue, Values};

pub struct DotParser;

pub(super) fn token_value_attr(value: &TokenValue) -> Attr {
    match value {
        TokenValue::Str(s) => Attr::Str(s.clone()),
        TokenValue::Int(i) => Attr::Int(*i),
        TokenValue::Float(f) => Attr::Float(*f),
    }
}

impl InfixParser for DotParser {
    fn name(&self) -> &str {
        "."
    }

    fn aliases(&self) -> Vec<String> {
        vec!["?.".to_owned()]
    }

    fn precedence(&self) -> i32 {
        512
    }

    fn description(&self) -> &str {
        "Get an attribute on a variable"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        let null_safe = token.str_value() == "?.";
        let mut token = parser.current_token().clone();
        let lineno = token.line();
        let mut arguments = expr::array_expression(lineno);
        let mut call_type = expr::ANY_CALL;
        let attribute;
        if parser
            .next_if(TokenType::Operator, Values::One("("))?
            .is_some()
        {
            attribute = parser.parse_expression(0)?;
            parser.expect_value(TokenType::Punctuation, ")")?;
        } else {
            token = parser.stream_mut().next()?;
            if token.test_type(TokenType::Name)
                || token.test_type(TokenType::Number)
                || (token.test_type(TokenType::Operator) && starts_with_name(token.str_value()))
            {
                attribute = expr::constant(token_value_attr(token.value()), token.line());
            } else {
                return Err(parser.error(
                    format!(
                        "Expected name or number, got value \"{}\" of type \"{}\".",
                        token.value(),
                        token.to_english()
                    ),
                    token.line(),
                ));
            }
        }
        let is_macro_target = left.kind().is_name()
            && left
                .name_attr()
                .is_some_and(|n| parser.imported_symbol("template", n).is_some() || n == "_self");
        if parser.test(TokenType::Operator, Values::One("(")) {
            call_type = expr::METHOD_CALL;
            arguments = parse_callable_arguments(parser, token.line(), true, is_macro_target)?;
        }
        if is_macro_target {
            let name = if attribute.kind() == NodeKind::ConstantExpression {
                MacroName::Literal(match attribute.attr("value") {
                    Some(Attr::Str(s)) => s.clone(),
                    Some(Attr::Int(i)) => i.to_string(),
                    Some(Attr::Float(f)) => TokenValue::Float(*f).to_string(),
                    _ => String::new(),
                })
            } else {
                MacroName::Dynamic(attribute)
            };
            let template = expr::macro_variable(left.name_attr(), left.line())?;
            let mut node = macro_reference(template, name, arguments, left.line());
            node.set_attr("_has_call_parentheses", call_type == expr::METHOD_CALL);
            return Ok(node);
        }
        Ok(get_attr(
            left,
            attribute,
            Some(arguments),
            call_type,
            lineno,
            null_safe,
        ))
    }
}
