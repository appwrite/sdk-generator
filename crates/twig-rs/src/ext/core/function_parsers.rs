//! The functions of the core extension that parse their own arguments:
//! `parent()`, `block()` and `attribute()`.

use crate::ast::Node;
use crate::ast::calls::{block_reference_expression, get_attr_any, parent_expression};
use crate::env::Function;
use crate::error::Error;
use crate::parser::{Param, Parser, extract_arguments};
use std::sync::Arc;

fn parse_parent(parser: &mut Parser<'_>, _args: Node, line: usize) -> Result<Node, Error> {
    let Some(block_name) = parser.peek_block_stack().map(str::to_owned) else {
        return Err(parser.error(
            "Calling the \"parent\" function outside of a block is forbidden.",
            line,
        ));
    };
    if !parser.has_inheritance() {
        return Err(parser.error(
            "Calling the \"parent\" function on a template that does not call \"extends\" or \"use\" is forbidden.",
            line,
        ));
    }
    Ok(parent_expression(&block_name, line))
}

fn parse_block(parser: &mut Parser<'_>, args: Node, line: usize) -> Result<Node, Error> {
    let params = [
        Param {
            name: "name",
            optional: false,
        },
        Param {
            name: "template",
            optional: true,
        },
    ];
    let mut args = extract_arguments("block", &params, &args, line, parser)?.into_iter();
    let name = args.next().unwrap_or_default();
    Ok(block_reference_expression(name, args.next(), line))
}

fn parse_attribute(parser: &mut Parser<'_>, args: Node, line: usize) -> Result<Node, Error> {
    let params = [
        Param {
            name: "variable",
            optional: false,
        },
        Param {
            name: "attribute",
            optional: false,
        },
        Param {
            name: "arguments",
            optional: true,
        },
    ];
    let mut args = extract_arguments("attribute", &params, &args, line, parser)?.into_iter();
    let variable = args.next().unwrap_or_default();
    let attribute = args.next().unwrap_or_default();
    Ok(get_attr_any(variable, attribute, args.next(), line))
}

/// `parent()`.
pub fn parent_function() -> Function {
    Function::new("parent").parser_callable(Arc::new(parse_parent))
}

/// `block(name, template = null)`.
pub fn block_function() -> Function {
    Function::new("block").parser_callable(Arc::new(parse_block))
}

/// `attribute(variable, attribute, arguments = null)`.
pub fn attribute_function() -> Function {
    Function::new("attribute").parser_callable(Arc::new(parse_attribute))
}
