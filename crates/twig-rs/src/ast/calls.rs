//! Constructors of the callable-related expression nodes: filters, functions,
//! tests, attribute access, macro and block references.

use super::expr::{
    ANY_CALL, assign_context_variable, clone_unmarked, conditional_ternary, constant,
    defined_test_inner, empty_node,
};
use super::kind::NodeKind as K;
use super::node::{Attr, Node};
use crate::env::{Filter, Function, Test};
use crate::error::Error;
use std::sync::Arc;

fn named(kind: K, nodes: Vec<(&str, Node)>, attrs: Vec<(&str, Attr)>, line: usize) -> Node {
    Node::new(
        kind,
        nodes.into_iter().map(|(k, n)| (k.to_owned(), n)).collect(),
        attrs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        line,
    )
}

/// `new TestExpression($node, $test, $arguments, $line)` (and subclasses).
pub fn test_expression(
    kind: K,
    node: Node,
    test: Arc<Test>,
    arguments: Option<Node>,
    line: usize,
) -> Node {
    let mut nodes = vec![("node", node)];
    if let Some(args) = arguments {
        nodes.push(("arguments", args));
    }
    let name = test.name().to_owned();
    named(
        kind,
        nodes,
        vec![
            ("name", Attr::Str(name)),
            ("type", Attr::Str("test".into())),
            ("twig_callable", Attr::Test(test)),
        ],
        line,
    )
}

/// `new DefinedTest($node, $test, $arguments, $line)`.
pub fn defined_test(
    node: Node,
    test: Arc<Test>,
    arguments: Option<Node>,
    line: usize,
) -> Result<Node, Error> {
    let node = defined_test_inner(node, line)?;
    Ok(test_expression(K::DefinedTest, node, test, arguments, line))
}

/// `new FilterExpression($node, $filter, $arguments, $line)` (and subclasses).
pub fn filter_expression(
    kind: K,
    node: Node,
    filter: Arc<Filter>,
    arguments: Node,
    line: usize,
) -> Result<Node, Error> {
    match kind {
        K::DefaultFilter => default_filter(node, filter, arguments, line),
        K::EscapeFilter => {
            let mut n = plain_filter(K::EscapeFilter, node, filter, arguments, line);
            n.set_attr("template_escaper", false);
            Ok(n)
        }
        K::RawFilter => Ok(plain_filter(K::RawFilter, node, filter, arguments, line)),
        _ => Ok(plain_filter(
            K::FilterExpression,
            node,
            filter,
            arguments,
            line,
        )),
    }
}

fn plain_filter(kind: K, node: Node, filter: Arc<Filter>, arguments: Node, line: usize) -> Node {
    let name = filter.name().to_owned();
    named(
        kind,
        vec![
            ("node", node),
            ("filter", constant(Attr::Str(name.clone()), line)),
            ("arguments", arguments),
        ],
        vec![
            ("name", Attr::Str(name)),
            ("type", Attr::Str("filter".into())),
            ("twig_callable", Attr::Filter(filter)),
        ],
        line,
    )
}

fn default_filter(
    node: Node,
    filter: Arc<Filter>,
    arguments: Node,
    line: usize,
) -> Result<Node, Error> {
    let node_line = node.line();
    let is_default = filter.name() == "default";
    let wraps = is_default && matches!(node.kind(), K::ContextVariable | K::GetAttrExpression);
    let test_source = clone_unmarked(&node);
    let default = plain_filter(
        K::FilterExpression,
        node,
        filter.clone(),
        arguments.clone(),
        node_line,
    );
    let inner = if wraps {
        let defined = Arc::new(Test::new("defined").always_allowed_in_sandbox());
        let test = defined_test(test_source, defined, Some(empty_node(0)), node_line)?;
        let otherwise = if arguments.is_empty() {
            constant(Attr::Str(String::new()), node_line)
        } else {
            match arguments.node("0") {
                Some(first) => clone_unmarked(first),
                None => {
                    return Err(Error::syntax(
                        "Node \"0\" does not exist for Node \"Twig\\Node\\Expression\\Filter\\DefaultFilter\".",
                    )
                    .at_line(line))
                }
            }
        };
        conditional_ternary(test, default, otherwise, node_line)
    } else {
        default
    };
    Ok(plain_filter(
        K::DefaultFilter,
        inner,
        filter,
        arguments,
        line,
    ))
}

/// `new FunctionExpression($function, $arguments, $line)` (and subclasses).
pub fn function_expression(kind: K, function: Arc<Function>, arguments: Node, line: usize) -> Node {
    let name = function.name().to_owned();
    named(
        kind,
        vec![("arguments", arguments)],
        vec![
            ("name", Attr::Str(name)),
            ("type", Attr::Str("function".into())),
            ("twig_callable", Attr::Function(function)),
        ],
        line,
    )
}

/// `new GetAttrExpression(...)`.
pub fn get_attr(
    node: Node,
    attribute: Node,
    arguments: Option<Node>,
    call_type: &str,
    line: usize,
    null_safe: bool,
) -> Node {
    let mut nodes = vec![("node", node), ("attribute", attribute)];
    if let Some(args) = arguments {
        nodes.push(("arguments", args));
    }
    named(
        K::GetAttrExpression,
        nodes,
        vec![
            ("type", Attr::Str(call_type.to_owned())),
            ("ignore_strict_check", Attr::Bool(false)),
            ("optimizable", Attr::Bool(!null_safe)),
            ("null_safe", Attr::Bool(null_safe)),
            ("is_short_circuited", Attr::Bool(false)),
            ("var_name", Attr::Null),
        ],
        line,
    )
}

/// `GetAttrExpression` for `any` call type without arguments (`attribute()` etc.).
pub fn get_attr_any(node: Node, attribute: Node, arguments: Option<Node>, line: usize) -> Node {
    get_attr(node, attribute, arguments, ANY_CALL, line, false)
}

/// The name of a macro reference: a literal or a dynamic expression.
pub enum MacroName {
    /// A name known at parse time.
    Literal(String),
    /// A name computed by an expression at run time.
    Dynamic(Node),
}

/// `new MacroReferenceExpression($template, $name, $arguments, $line)`.
pub fn macro_reference(template: Node, name: MacroName, arguments: Node, line: usize) -> Node {
    let mut nodes = vec![("template", template), ("arguments", arguments)];
    let name_attr = match name {
        MacroName::Literal(s) => Attr::Str(s),
        MacroName::Dynamic(n) => {
            nodes.push(("name", n));
            Attr::Null
        }
    };
    let mut node = named(
        K::MacroReferenceExpression,
        nodes,
        vec![("name", name_attr)],
        line,
    );
    node.set_attr("_has_call_parentheses", true);
    node
}

/// `new BlockReferenceExpression($name, $template, $line)`.
pub fn block_reference_expression(name: Node, template: Option<Node>, line: usize) -> Node {
    let mut nodes = vec![("name", name)];
    if let Some(t) = template {
        nodes.push(("template", t));
    }
    named(
        K::BlockReferenceExpression,
        nodes,
        vec![("output", Attr::Bool(false))],
        line,
    )
}

/// `new ParentExpression($name, $line)`.
pub fn parent_expression(name: &str, line: usize) -> Node {
    named(
        K::ParentExpression,
        vec![],
        vec![
            ("output", Attr::Bool(false)),
            ("name", Attr::Str(name.to_owned())),
        ],
        line,
    )
}

/// `new AssignContextVariable` from an existing variable node.
#[cfg_attr(not(feature = "unstable-ast"), allow(dead_code))]
pub fn to_assign_variable(node: &Node) -> Result<Node, Error> {
    assign_context_variable(node.name_attr().unwrap_or_default(), node.line())
}
