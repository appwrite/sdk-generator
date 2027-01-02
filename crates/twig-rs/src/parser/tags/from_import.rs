use super::TokenParser;
use crate::ast::{Node, expr, stmt};
use crate::error::Error;
use crate::parser::Parser;
use crate::token::{Token, TokenType, Values};

/// `{% import "macros.twig" as m %}`.
pub struct ImportTokenParser;

impl TokenParser for ImportTokenParser {
    fn tag(&self) -> &str {
        "import"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let template = parser.parse_expression(0)?;
        parser.expect_value(TokenType::Name, "as")?;
        let name = parser.expect(TokenType::Name)?.str_value().to_owned();
        let var = expr::assign_macro_variable(
            expr::macro_variable(Some(&name), token.line())?,
            parser.is_main_scope(),
        );
        parser.expect(TokenType::BlockEnd)?;
        parser.add_imported_symbol("template", &name, None, None);
        Ok(stmt::import(template, var, token.line()))
    }
}

/// `{% from "macros.twig" import a, b as c %}`.
pub struct FromTokenParser;

impl TokenParser for FromTokenParser {
    fn tag(&self) -> &str {
        "from"
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        let template = parser.parse_expression(0)?;
        parser.expect_value(TokenType::Name, "import")?;
        let mut targets: Vec<(String, String)> = Vec::new();
        loop {
            let name = parser.expect(TokenType::Name)?.str_value().to_owned();
            let alias = if parser.next_if_name("as")?.is_some() {
                parser.expect(TokenType::Name)?.str_value().to_owned()
            } else {
                name.clone()
            };
            // validates the alias like `new AssignContextVariable()`
            expr::assign_context_variable(&alias, token.line())?;
            match targets.iter_mut().find(|(n, _)| *n == name) {
                Some(slot) => slot.1 = alias,
                None => targets.push((name, alias)),
            }
            if parser
                .next_if(TokenType::Punctuation, Values::One(","))?
                .is_none()
            {
                break;
            }
        }
        parser.expect(TokenType::BlockEnd)?;
        let mut internal_var = expr::macro_variable(None, token.line())?;
        // Hidden attribute (not dumped): links the references to this tag's namespace.
        internal_var.set_attr("_ns", parser.next_macro_namespace_id());
        let internal_ref = expr::assign_macro_variable(internal_var, parser.is_main_scope());
        let node = stmt::import(template, internal_ref.clone(), token.line());
        // A bare `my_macro()` call is resolved to a macro reference via this "function" symbol.
        for (name, alias) in &targets {
            parser.add_imported_symbol("function", alias, Some(name), Some(internal_ref.clone()));
        }
        Ok(node)
    }
}
