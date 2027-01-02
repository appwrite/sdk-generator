//! Constructors of the expression nodes (`Twig\Node\Expression\*`).
//!
//! Each function mirrors the PHP constructor, including attributes and validation.

use super::kind::NodeKind as K;
use super::node::{Attr, Node};
use crate::error::Error;

/// The prefix PHP prepends to variable names that clash with internal ones.
pub const RESERVED_NAME_PREFIX: &str = "\u{035C}";
const RESERVED_NAMES: [&str; 5] = ["varargs", "context", "macros", "blocks", "this"];

/// `Template::ANY_CALL`, `ARRAY_CALL`, `METHOD_CALL`.
pub const ANY_CALL: &str = "any";
/// Attribute access `a[b]` (`Template::ARRAY_CALL`).
pub const ARRAY_CALL: &str = "array";
/// Method call `a.b()` (`Template::METHOD_CALL`).
pub const METHOD_CALL: &str = "method";

fn named(kind: K, nodes: Vec<(&str, Node)>, attrs: Vec<(&str, Attr)>, line: usize) -> Node {
    Node::new(
        kind,
        nodes.into_iter().map(|(k, n)| (k.to_owned(), n)).collect(),
        attrs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        line,
    )
}

fn is_reserved_literal(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "true" | "false" | "none" | "null"
    )
}

/// `new ConstantExpression($value, $line)`.
pub fn constant(value: impl Into<Attr>, line: usize) -> Node {
    named(
        K::ConstantExpression,
        vec![],
        vec![("value", value.into())],
        line,
    )
}

/// A constant holding PHP `null`.
pub fn constant_null(line: usize) -> Node {
    constant(Attr::Null, line)
}

/// `new EmptyExpression($line)`.
pub fn empty_expression(line: usize) -> Node {
    named(K::EmptyExpression, vec![], vec![], line)
}

fn name_attrs(name: &str) -> Vec<(&'static str, Attr)> {
    vec![
        ("name", Attr::Str(name.to_owned())),
        ("ignore_strict_check", Attr::Bool(false)),
        ("always_defined", Attr::Bool(false)),
    ]
}

/// `new ContextVariable($name, $line)`.
pub fn context_variable(name: &str, line: usize) -> Node {
    named(K::ContextVariable, vec![], name_attrs(name), line)
}

/// `new AssignContextVariable($name, $line)`.
pub fn assign_context_variable(name: &str, line: usize) -> Result<Node, Error> {
    if is_reserved_literal(name) {
        return Err(
            Error::syntax(format!("You cannot assign a value to \"{name}\".")).at_line(line),
        );
    }
    Ok(named(
        K::AssignContextVariable,
        vec![],
        name_attrs(name),
        line,
    ))
}

fn temp_name(kind: K, name: Option<&str>, line: usize) -> Result<Node, Error> {
    let value = match name {
        None => Attr::Null,
        Some(n) => {
            if !n.is_empty() && n != "0" && is_reserved_literal(n) {
                return Err(
                    Error::syntax(format!("You cannot assign a value to \"{n}\".")).at_line(line),
                );
            }
            if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) {
                match n.parse::<i64>() {
                    Ok(i) => Attr::Int(i),
                    Err(_) => Attr::Str(n.to_owned()),
                }
            } else if RESERVED_NAMES.contains(&n) {
                Attr::Str(format!("{RESERVED_NAME_PREFIX}{n}"))
            } else {
                Attr::Str(n.to_owned())
            }
        }
    };
    Ok(named(kind, vec![], vec![("name", value)], line))
}

/// `new LocalVariable($name, $line)`.
pub fn local_variable(name: Option<&str>, line: usize) -> Result<Node, Error> {
    temp_name(K::LocalVariable, name, line)
}

/// `new MacroVariable($name, $line)`.
pub fn macro_variable(name: Option<&str>, line: usize) -> Result<Node, Error> {
    temp_name(K::MacroVariable, name, line)
}

/// `new AssignMacroVariable($var, $global)`.
pub fn assign_macro_variable(var: Node, global: bool) -> Node {
    let line = var.line();
    named(
        K::AssignMacroVariable,
        vec![("var", var)],
        vec![("global", Attr::Bool(global))],
        line,
    )
}

/// `new ArrayExpression([], $line)`.
pub fn array_expression(line: usize) -> Node {
    named(
        K::ArrayExpression,
        vec![],
        vec![("_index", Attr::Int(-1))],
        line,
    )
}

/// `ArrayExpression::addElement()`; without a key the next integer index is used.
pub fn array_add_element(array: &mut Node, value: Node, key: Option<Node>) {
    let key = match key {
        Some(k) => k,
        None => {
            let next = array.attr("_index").and_then(Attr::as_int).unwrap_or(-1) + 1;
            array.set_attr("_index", Attr::Int(next));
            constant(Attr::Int(next), value.line())
        }
    };
    let n = array.len();
    array.children_mut().push((n.to_string(), key));
    array.children_mut().push(((n + 1).to_string(), value));
}

/// `ArrayExpression::getKeyValuePairs()`.
pub fn array_pairs(array: &Node) -> Vec<(&Node, &Node)> {
    array
        .children()
        .chunks(2)
        .filter_map(|c| match c {
            [k, v] => Some((&k.1, &v.1)),
            _ => None,
        })
        .collect()
}

/// `ArrayExpression::isSequence()`.
pub fn array_is_sequence(array: &Node) -> bool {
    array_pairs(array).iter().enumerate().all(|(i, (key, _))| {
        let value = match key.kind() {
            K::LocalVariable | K::MacroVariable => key.attr("name"),
            K::ConstantExpression => key.attr("value"),
            _ => return false,
        };
        matches!(value, Some(Attr::Int(v)) if *v == i as i64)
    })
}

/// `new ListExpression($items, $line)`.
pub fn list_expression(items: Vec<Node>, line: usize) -> Node {
    Node::with_list(K::ListExpression, items, line)
}

/// `new ArrowFunctionExpression($expr, $names, $line)`.
pub fn arrow_function(expr: Node, names: Node, line: usize) -> Result<Node, Error> {
    let names = if names.kind() == K::ContextVariable {
        let name = names.name_attr().unwrap_or_default().to_owned();
        list_expression(vec![assign_context_variable(&name, names.line())?], line)
    } else {
        names
    };
    if names.kind() != K::ListExpression {
        return Err(Error::syntax(
            "The arrow function argument must be a list of variables or a single variable.",
        )
        .at_line(names.line()));
    }
    Ok(named(
        K::ArrowFunctionExpression,
        vec![("expr", expr), ("names", names)],
        vec![],
        line,
    ))
}

/// `new <Unary>($node, $line)`.
pub fn unary(kind: K, node: Node, line: usize) -> Node {
    let node = if kind == K::NotUnary {
        true_test_wrap(node)
    } else {
        node
    };
    named(
        kind,
        vec![("node", node)],
        vec![("with_parentheses", Attr::Bool(false))],
        line,
    )
}

/// `TrueTest::wrap()`: wraps an expression of unknown type in a `true` test.
pub fn true_test_wrap(node: Node) -> Node {
    if node.kind().returns_primitive() {
        return node;
    }
    let line = node.line();
    let test = std::sync::Arc::new(crate::env::Test::new("true").always_allowed_in_sandbox());
    super::calls::test_expression(K::TrueTest, node, test, None, line)
}

/// A deep clone without the parser's bookkeeping marks (PHP `clone`).
pub fn clone_unmarked(node: &Node) -> Node {
    let mut copy = node.clone();
    strip_marks(&mut copy);
    copy
}

fn strip_marks(node: &mut Node) {
    node.remove_attr("_ep");
    for (_, child) in node.children_mut() {
        strip_marks(child);
    }
}

/// `new <Binary>($left, $right, $line)`, including the special constructors.
pub fn binary(kind: K, left: Node, right: Node, line: usize) -> Result<Node, Error> {
    match kind {
        K::AndBinary | K::OrBinary | K::XorBinary => Ok(plain_binary(
            kind,
            true_test_wrap(left),
            true_test_wrap(right),
            line,
        )),
        K::ElvisBinary => {
            let test = true_test_wrap(clone_unmarked(&left));
            let mut left = left;
            left.set_attr("always_defined", true);
            let mut node = plain_binary(kind, left, right, line);
            node.set_node("test", test);
            Ok(node)
        }
        K::NullCoalesceBinary => Ok(null_coalesce(left, right, line)?),
        K::SetBinary => {
            let name = left.name_attr().unwrap_or_default().to_owned();
            let left = assign_context_variable(&name, left.line())?;
            Ok(plain_binary(kind, left, right, line))
        }
        K::MatchesBinary => {
            if right.kind() == K::ConstantExpression {
                crate::ast::regex::check_regex(&right, line)?;
            }
            Ok(plain_binary(kind, left, right, line))
        }
        K::SequenceDestructuringSetBinary => {
            for (_, value) in array_pairs(&left) {
                if !matches!(value.kind(), K::EmptyExpression | K::AssignContextVariable) {
                    return Err(Error::syntax(format!(
                        "Cannot assign to \"{}\", only variables can be assigned in sequence destructuring.",
                        php_class(value.kind())
                    ))
                    .at_line(line));
                }
            }
            Ok(plain_binary(kind, left, right, line))
        }
        K::ObjectDestructuringSetBinary => {
            for (_, value) in array_pairs(&left) {
                if value.kind() != K::AssignContextVariable {
                    return Err(Error::syntax(format!(
                        "Cannot assign to \"{}\", only variables can be assigned in object/mapping destructuring.",
                        php_class(value.kind())
                    ))
                    .at_line(line));
                }
            }
            Ok(plain_binary(kind, left, right, line))
        }
        _ => Ok(plain_binary(kind, left, right, line)),
    }
}

/// The fully qualified PHP class name, as PHP prints `$node::class`.
pub fn php_class(kind: K) -> String {
    let ns = match kind {
        k if k.is_binary() => "Twig\\Node\\Expression\\Binary\\",
        k if k.is_unary() => "Twig\\Node\\Expression\\Unary\\",
        K::ContextVariable
        | K::AssignContextVariable
        | K::LocalVariable
        | K::MacroVariable
        | K::AssignMacroVariable => "Twig\\Node\\Expression\\Variable\\",
        K::ConditionalTernary => "Twig\\Node\\Expression\\Ternary\\",
        K::DefaultFilter | K::EscapeFilter | K::RawFilter => "Twig\\Node\\Expression\\Filter\\",
        K::EnumCasesFunction | K::EnumFunction | K::RenderSandboxedFunction => {
            "Twig\\Node\\Expression\\FunctionNode\\"
        }
        K::ConstantTest
        | K::DefinedTest
        | K::DivisiblebyTest
        | K::EvenTest
        | K::NonStringCoercingInputTest
        | K::NullTest
        | K::OddTest
        | K::SameAsFalseTest
        | K::SameAsTrueTest
        | K::SameasTest
        | K::TrueTest => "Twig\\Node\\Expression\\Test\\",
        k if k.is_expression() => "Twig\\Node\\Expression\\",
        _ => "Twig\\Node\\",
    };
    format!("{ns}{}", kind.php_name())
}

fn plain_binary(kind: K, left: Node, right: Node, line: usize) -> Node {
    named(kind, vec![("left", left), ("right", right)], vec![], line)
}

fn null_coalesce(left: Node, right: Node, line: usize) -> Result<Node, Error> {
    let left_line = left.line();
    let defined = std::sync::Arc::new(crate::env::Test::new("defined").always_allowed_in_sandbox());
    let mut test = super::calls::defined_test(
        clone_unmarked(&left),
        defined,
        Some(empty_node(0)),
        left_line,
    )?;
    // PHP shares `$left` between the "left" child and the null test, so the
    // `always_defined` flag set afterwards is visible in both places.
    let mut left = left;
    left.set_attr("always_defined", true);
    // An attribute is read once: the null test keeps the value for the "left" child.
    let value = if left.kind() == K::GetAttrExpression {
        let variable = coalesce_variable();
        let value = coalesced_value(&variable, Some(left), left_line);
        left = coalesced_value(&variable, None, left_line);
        value
    } else {
        left.clone()
    };
    if left.kind() != K::BlockReferenceExpression {
        let null = std::sync::Arc::new(crate::env::Test::new("null").always_allowed_in_sandbox());
        let null_test =
            super::calls::test_expression(K::NullTest, value, null, Some(empty_node(0)), left_line);
        let not = unary(K::NotUnary, null_test, left_line);
        test = plain_binary(
            K::AndBinary,
            true_test_wrap(test),
            true_test_wrap(not),
            left_line,
        );
    }
    let mut node = plain_binary(K::NullCoalesceBinary, left, right, line);
    node.set_node("test", test);
    Ok(node)
}

/// A local variable name no template can declare, unique to one `??` expression.
fn coalesce_variable() -> String {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    format!(
        "??{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

/// `new CoalescedValueExpression()`: with a `value` it evaluates and keeps it, without one it
/// hands the kept value over.
fn coalesced_value(variable: &str, value: Option<Node>, line: usize) -> Node {
    let children = value.map(|v| vec![("value".into(), v)]).unwrap_or_default();
    let mut node = Node::new(K::CoalescedValueExpression, children, vec![], line);
    node.set_attr("_var", variable);
    node
}

/// `new EmptyNode($line)`.
pub fn empty_node(line: usize) -> Node {
    Node::new(K::EmptyNode, vec![], vec![], line)
}

/// `new Nodes($children, $line)` with numbered keys.
pub fn nodes(children: Vec<Node>, line: usize) -> Node {
    Node::with_list(K::Nodes, children, line)
}

/// `new ConditionalTernary($test, $left, $right, $line)`.
pub fn conditional_ternary(test: Node, left: Node, right: Node, line: usize) -> Node {
    named(
        K::ConditionalTernary,
        vec![
            ("test", true_test_wrap(test)),
            ("left", left),
            ("right", right),
        ],
        vec![],
        line,
    )
}

/// The checks of the `DefinedTest` constructor; returns the node flagged for the test.
pub fn defined_test_inner(mut node: Node, line: usize) -> Result<Node, Error> {
    if !node.kind().supports_defined_test() {
        return Err(
            Error::syntax("The \"defined\" test only works with simple variables.").at_line(line),
        );
    }
    node.set_attr("_defined_test", true);
    if node.kind() == K::GetAttrExpression {
        change_ignore_strict_check(&mut node);
    }
    Ok(node)
}

/// `GetAttrExpression::changeIgnoreStrictCheck()`: applied to the whole attribute chain.
fn change_ignore_strict_check(node: &mut Node) {
    node.set_attr("optimizable", false);
    node.set_attr("ignore_strict_check", true);
    if let Some(inner) = node.node_mut("node")
        && inner.kind() == K::GetAttrExpression
    {
        change_ignore_strict_check(inner);
    }
}
