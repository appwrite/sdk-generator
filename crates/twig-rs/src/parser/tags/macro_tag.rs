use super::TokenParser;
use crate::ast::{Node, NodeKind, expr, stmt};
use crate::error::Error;
use crate::parser::{EndTest, Parser, docs};
use crate::token::{Token, TokenType, Values};

/// `{% macro name(args) %}...{% endmacro %}`.
pub struct MacroTokenParser;

impl TokenParser for MacroTokenParser {
    fn tag(&self) -> &str {
        "macro"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let lineno = token.line();
        let name = parser.expect(TokenType::Name)?.str_value().to_owned();
        let (arguments, variadic) = parse_definition(parser, &name)?;
        parser.expect(TokenType::BlockEnd)?;
        parser.push_local_scope();
        let end = |t: &Token| t.test_name("endmacro");
        let body = parser.subparse(Some(&EndTest::new("macro", &end)), true)?;
        if let Some(t) = parser.next_if(TokenType::Name, Values::Any)? {
            let value = t.str_value();
            if value != name {
                return Err(parser.error(
                    format!("Expected endmacro for macro \"{name}\" (but \"{value}\" given)."),
                    parser.current_token().line(),
                ));
            }
        }
        parser.pop_local_scope();
        parser.expect(TokenType::BlockEnd)?;
        let macro_node = stmt::macro_node(
            &name,
            stmt::body(vec![body], 0),
            arguments,
            lineno,
            variadic.as_deref(),
        )
        .map_err(|e| with_source(parser, e))?;
        parser.set_macro(&name, macro_node);
        parser.set_macro_documentation_target(&name);
        Ok(stmt::macro_declaration(&name, lineno))
    }
}

fn with_source(parser: &Parser<'_>, mut e: Error) -> Error {
    if e.template_name().is_none() {
        e.set_source(Some(parser.stream().source()));
    }
    e
}

fn parse_definition(
    parser: &mut Parser<'_>,
    macro_name: &str,
) -> Result<(Node, Option<String>), Error> {
    let mut arguments = expr::array_expression(parser.current_token().line());
    let mut variadic: Option<String> = None;
    parser.expect_msg(
        TokenType::Operator,
        Values::One("("),
        "A list of arguments must begin with an opening parenthesis",
    )?;
    while !parser.test(TokenType::Punctuation, Values::One(")")) {
        if !arguments.is_empty() {
            parser.expect_msg(
                TokenType::Punctuation,
                Values::One(","),
                "Arguments must be separated by a comma",
            )?;
            if parser.test(TokenType::Punctuation, Values::One(")")) {
                break;
            }
        }
        if parser
            .next_if(TokenType::Operator, Values::One("..."))?
            .is_some()
        {
            let token = parser.expect_msg(
                TokenType::Name,
                Values::Any,
                "A variadic argument must be a name",
            )?;
            let local = expr::local_variable(Some(token.str_value()), token.line())?;
            let mut v = local.name_attr().unwrap_or_default().to_owned();
            if let Some(stripped) = v.strip_prefix(expr::RESERVED_NAME_PREFIX) {
                v = stripped.to_owned();
            }
            variadic = Some(v.clone());
            if parser.test(TokenType::Operator, Values::One("=")) {
                return Err(parser.error(
                    format!(
                        "The variadic argument \"{v}\" in macro \"{macro_name}\" cannot have a default value."
                    ),
                    token.line(),
                ));
            }
            if parser
                .next_if(TokenType::Punctuation, Values::One(","))?
                .is_some()
                && !parser.test(TokenType::Punctuation, Values::One(")"))
            {
                return Err(parser.error(
                    format!(
                        "The variadic argument \"{v}\" in macro \"{macro_name}\" must be the last one."
                    ),
                    token.line(),
                ));
            }
            break;
        }
        let token =
            parser.expect_msg(TokenType::Name, Values::Any, "An argument must be a name")?;
        let mut arg_name = expr::local_variable(Some(token.str_value()), token.line())?;
        docs::add(&mut arg_name, &[&token]);
        let default = if let Some(eq) = parser.next_if(TokenType::Operator, Values::One("="))? {
            let default = parser.parse_expression(0)?;
            (default, eq)
        } else {
            let mut d = expr::constant_null(parser.current_token().line());
            d.set_attr("is_implicit", true);
            (d, token.clone())
        };
        let (default, error_token) = default;
        if !check_constant_expression(&default) {
            return Err(parser.error(
                "A default value for an argument must be a constant (a boolean, a string, a number, a sequence, or a mapping).",
                error_token.line(),
            ));
        }
        expr::array_add_element(&mut arguments, default, Some(arg_name));
    }
    parser.expect_msg(
        TokenType::Punctuation,
        Values::One(")"),
        "A list of arguments must be closed by a parenthesis",
    )?;
    Ok((arguments, variadic))
}

/// Checks that the node only contains "constant" elements.
fn check_constant_expression(node: &Node) -> bool {
    matches!(
        node.kind(),
        NodeKind::ConstantExpression
            | NodeKind::ArrayExpression
            | NodeKind::NegUnary
            | NodeKind::PosUnary
    ) && node
        .children()
        .iter()
        .all(|(_, n)| check_constant_expression(n))
}
