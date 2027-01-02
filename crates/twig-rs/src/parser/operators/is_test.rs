//! The `is` and `is not` test operators (`IsExpressionParser`).

use super::InfixParser;
use super::arguments::parse_named_arguments;
use crate::ast::calls::{MacroName, defined_test, macro_reference, test_expression};
use crate::ast::{Node, NodeKind, expr};
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

/// `expr is test`.
pub struct IsParser;

/// `expr is not test`.
pub struct IsNotParser;

fn parse_is(
    parser: &mut Parser<'_>,
    left: Node,
    token: &Token,
    precedence: i32,
) -> Result<Node, Error> {
    let test = parser.get_test(token.line())?;
    let arguments = if parser.test(TokenType::Operator, Values::One("(")) {
        Some(parse_named_arguments(parser, true)?)
    } else if test.has_one_mandatory_argument() {
        Some(expr::nodes(vec![parser.parse_expression(precedence)?], 0))
    } else {
        None
    };
    let mut left = left;
    if test.name() == "defined" {
        let alias = if left.kind().is_name() {
            left.name_attr()
                .and_then(|n| parser.imported_symbol("function", n))
        } else {
            None
        };
        if let Some((macro_name, reference)) = alias {
            let line = left.line();
            let template = reference
                .as_ref()
                .and_then(|r| r.node("var"))
                .cloned()
                .unwrap_or_default();
            let mut node = macro_reference(
                template,
                MacroName::Literal(macro_name.unwrap_or_default()),
                expr::array_expression(line),
                line,
            );
            node.set_attr("_has_call_parentheses", false);
            left = node;
        }
        if left.kind() == NodeKind::MacroReferenceExpression && left.flag("_has_call_parentheses") {
            parser.deprecate(Deprecation::twig(
                "3.29",
                format!(
                    "Using parentheses when testing a macro with the \"defined\" test is deprecated and will throw a SyntaxError in Twig 4.0; remove the parentheses after the macro name in \"{}\" at line {}.",
                    parser.stream().source().name(),
                    left.line()
                ),
            ));
        }
    }
    let line = parser.current_token().line();
    let kind = test.node_kind();
    if kind == NodeKind::DefinedTest {
        return defined_test(left, test, arguments, line);
    }
    Ok(test_expression(kind, left, test, arguments, line))
}

impl InfixParser for IsParser {
    fn name(&self) -> &str {
        "is"
    }

    fn precedence(&self) -> i32 {
        100
    }

    fn description(&self) -> &str {
        "Twig tests"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        parse_is(parser, left, &token, self.precedence())
    }
}

impl InfixParser for IsNotParser {
    fn name(&self) -> &str {
        "is not"
    }

    fn precedence(&self) -> i32 {
        100
    }

    fn description(&self) -> &str {
        "Twig tests"
    }

    fn parse(&self, parser: &mut Parser<'_>, left: Node, token: Token) -> Result<Node, Error> {
        let test = parse_is(parser, left, &token, self.precedence())?;
        Ok(expr::unary(NodeKind::NotUnary, test, token.line()))
    }
}
