//! AST-level tests: the dump format, node accessors, constructors and the
//! correctness visitor, driven through the parser where possible.

use super::helpers::*;
use crate::ast::calls::{
    block_reference_expression, get_attr_any, parent_expression, to_assign_variable,
};
use crate::ast::dump::dump;
use crate::ast::{Attr, LINE_UNKNOWN, Node, NodeKind as K, expr};
use crate::env::{Environment, Filter, Test};

fn env() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &["upper"], &["max"], &["null", "odd"]);
    env
}

#[test]
fn dump_formats_every_attribute_type() {
    let mut node = expr::constant(Attr::Float(1.5), 1);
    node.set_attr("value", Attr::Float(1.5));
    node.set_attr(
        "list",
        Attr::List(vec![Attr::Int(1), Attr::Null, Attr::Bool(true)]),
    );
    node.set_attr("map", Attr::Map(vec![("k".into(), Attr::Str("v".into()))]));
    node.set_attr("empty", Attr::Map(vec![]));
    node.set_attr("test", Attr::Test(std::sync::Arc::new(Test::new("odd"))));
    node.set_attr(
        "filter",
        Attr::Filter(std::sync::Arc::new(Filter::new("upper"))),
    );
    node.set_attr("hidden", true);
    node.set_attr("_hidden", true);
    node.set_documentation(Some("a \"doc\"".into()));
    node.set_tag("mytag");
    let text = dump(&node);
    let expected = "\
ConstantExpression line=1 tag=mytag doc=\"a \\\"doc\\\"\"
  attr empty = []
  attr filter = filter(\"upper\")
  attr hidden = true
  attr list = [1, null, true]
  attr map = {\"k\": \"v\"}
  attr test = test(\"odd\")
  attr value = float(0x3ff8000000000000)
";
    assert_eq!(text, expected);
}

#[test]
fn dump_escapes_strings_like_json_encode() {
    let node = expr::constant(
        "a\"b\\c\n\r\t\u{8}\u{c}\u{1}/é\u{2028}\u{2029}",
        LINE_UNKNOWN,
    );
    let text = dump(&node);
    assert!(text.starts_with("ConstantExpression line=-1\n"), "{text}");
    assert!(
        text.contains("attr value = \"a\\\"b\\\\c\\n\\r\\t\\b\\f\\u0001/é\\u2028\\u2029\""),
        "{text}"
    );
}

#[test]
fn dump_nests_node_attributes() {
    let mut outer = Node::new(K::Nodes, vec![], vec![], 0);
    outer.set_attr("inner", Attr::Node(Box::new(expr::constant(1, 2))));
    let text = dump(&outer);
    assert_eq!(
        text,
        "Nodes line=0\n  attr inner =\n    ConstantExpression line=2\n      attr value = 1\n"
    );
}

#[test]
fn node_accessors() {
    let mut n = Node::default();
    assert_eq!(n.kind(), K::EmptyNode);
    assert!(n.is_empty());
    n.set_line(7);
    assert_eq!(n.line(), 7);
    n.push_node(expr::constant(1, 1));
    n.push_node(expr::constant(2, 1));
    n.set_node("x", expr::constant(3, 1));
    n.push_node(expr::constant(4, 1));
    let keys: Vec<&str> = n.children().iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, vec!["0", "1", "x", "2"]);
    assert_eq!(n.len(), 4);
    assert!(n.remove_node("x").is_some());
    assert!(n.remove_node("x").is_none());
    n.set_attr("a", String::from("s"));
    n.set_attr("b", 3_i64);
    n.set_attr("c", Attr::Null);
    if let Some(Attr::Str(s)) = n.attr_mut("a") {
        s.push('!');
    }
    assert_eq!(n.attr("a").and_then(Attr::as_str), Some("s!"));
    assert_eq!(n.attr("b").and_then(Attr::as_int), Some(3));
    assert!(n.attr("c").is_some_and(Attr::is_null));
    assert_eq!(n.attr("b").and_then(Attr::as_str), None);
    assert_eq!(n.attr("a").and_then(Attr::as_int), None);
    assert_eq!(n.attr("a").and_then(Attr::as_bool), None);
    assert_eq!(n.attr("a").and_then(Attr::as_node), None);
    assert!(n.attr_mut("zzz").is_none());
    assert!(n.remove_attr("a").is_some());
    assert!(!n.has_attr("a"));
    assert!(Node::is_internal_attr("_ep"));
    assert!(!Node::is_internal_attr("ep"));
    let inner = Attr::Node(Box::default());
    assert!(inner.as_node().is_some());
    assert_eq!(Attr::from(true), Attr::Bool(true));
    assert_eq!(Attr::from("x"), Attr::Str("x".into()));
}

#[test]
fn node_kind_names_round_trip() {
    for kind in [
        K::ConstantExpression,
        K::ModuleNode,
        K::NegUnary,
        K::AddBinary,
        K::DefinedTest,
        K::SetNode,
    ] {
        assert_eq!(K::from_php_name(kind.php_name()), Some(kind));
    }
    assert_eq!(K::from_php_name("NoSuchNode"), None);
    assert!(K::Nodes.is_container());
    assert!(!K::ConstantExpression.is_container());
    assert!(K::MacroReferenceExpression.is_expression());
    assert!(K::AssignMacroVariable.is_expression());
    assert!(!K::TextNode.is_expression());
    assert!(K::ArrayExpression.supports_defined_test());
    assert!(!K::AddBinary.supports_defined_test());
}

#[test]
fn php_class_names_by_namespace() {
    let rows = [
        (
            K::ContextVariable,
            "Twig\\Node\\Expression\\Variable\\ContextVariable",
        ),
        (
            K::ConditionalTernary,
            "Twig\\Node\\Expression\\Ternary\\ConditionalTernary",
        ),
        (
            K::DefaultFilter,
            "Twig\\Node\\Expression\\Filter\\DefaultFilter",
        ),
        (K::TrueTest, "Twig\\Node\\Expression\\Test\\TrueTest"),
        (K::AddBinary, "Twig\\Node\\Expression\\Binary\\AddBinary"),
        (K::NegUnary, "Twig\\Node\\Expression\\Unary\\NegUnary"),
        (K::TextNode, "Twig\\Node\\TextNode"),
        (
            K::ConstantExpression,
            "Twig\\Node\\Expression\\ConstantExpression",
        ),
    ];
    for (kind, expected) in rows {
        assert_eq!(expr::php_class(kind), expected);
    }
    assert!(expr::php_class(K::EnumFunction).contains("EnumFunction"));
}

#[test]
fn variable_constructors_validate_names() {
    for name in ["true", "FALSE", "None", "null"] {
        let e = expr::assign_context_variable(name, 3).unwrap_err();
        assert_eq!(
            e.message(),
            format!("You cannot assign a value to \"{name}\" at line 3.")
        );
    }
    assert!(expr::assign_context_variable("ok", 1).is_ok());
    let local = expr::local_variable(Some("0"), 1).unwrap();
    assert_eq!(local.attr("name"), Some(&Attr::Int(0)));
    let local = expr::local_variable(Some("macros"), 1).unwrap();
    assert!(
        local
            .name_attr()
            .unwrap()
            .starts_with(expr::RESERVED_NAME_PREFIX)
    );
}

#[test]
fn array_helpers() {
    let mut a = expr::array_expression(1);
    expr::array_add_element(&mut a, expr::constant("x", 1), None);
    expr::array_add_element(&mut a, expr::constant("y", 1), Some(expr::constant("k", 1)));
    assert_eq!(expr::array_pairs(&a).len(), 2);
    assert!(!expr::array_is_sequence(&a));
    let mut b = expr::array_expression(1);
    expr::array_add_element(&mut b, expr::constant("x", 1), None);
    expr::array_add_element(&mut b, expr::constant("y", 1), None);
    assert!(expr::array_is_sequence(&b));
    let mut c = expr::array_expression(1);
    expr::array_add_element(
        &mut c,
        expr::constant("x", 1),
        Some(expr::context_variable("k", 1)),
    );
    assert!(!expr::array_is_sequence(&c));
    let mut odd = expr::array_expression(1);
    odd.children_mut().push(("0".into(), expr::constant(0, 1)));
    assert!(expr::array_pairs(&odd).is_empty());
}

#[test]
fn call_node_constructors() {
    let get = get_attr_any(
        expr::context_variable("a", 1),
        expr::constant("b", 1),
        None,
        1,
    );
    assert_eq!(get.attr("type"), Some(&Attr::Str("any".into())));
    let block = block_reference_expression(expr::constant("x", 1), Some(expr::constant("t", 1)), 2);
    assert!(block.has_node("template"));
    let block = block_reference_expression(expr::constant("x", 1), None, 2);
    assert!(!block.has_node("template"));
    let parent = parent_expression("main", 4);
    assert_eq!(parent.kind(), K::ParentExpression);
    assert_eq!(parent.name_attr(), Some("main"));
    let var = to_assign_variable(&expr::context_variable("v", 5)).unwrap();
    assert_eq!(var.kind(), K::AssignContextVariable);
}

#[test]
fn escape_and_default_filters() {
    let mut env = env();
    env.add_filter(Filter::new("escape").node_class(K::EscapeFilter));
    env.add_filter(Filter::new("raw").node_class(K::RawFilter));
    env.add_filter(Filter::new("default").node_class(K::DefaultFilter));
    let n = parse_expr(&env, "a|escape");
    assert_eq!(n.kind(), K::EscapeFilter);
    assert!(!n.flag("template_escaper"));
    assert_eq!(parse_expr(&env, "a|raw").kind(), K::RawFilter);
    // `default` on a variable becomes `a is defined ? a|default : ''`
    let n = parse_expr(&env, "a|default");
    assert_eq!(n.kind(), K::DefaultFilter);
    let n = child(&n, "node").clone();
    assert_eq!(n.kind(), K::ConditionalTernary);
    assert_eq!(
        child(&n, "right").attr("value"),
        Some(&Attr::Str(String::new()))
    );
    let n = parse_expr(&env, "a.b|default('x')");
    let n = child(&n, "node").clone();
    assert_eq!(
        child(&n, "right").attr("value"),
        Some(&Attr::Str("x".into()))
    );
    // not a name: no wrapping
    let n = parse_expr(&env, "1|default(2)");
    assert_eq!(n.kind(), K::DefaultFilter);
    assert_eq!(child(&n, "node").kind(), K::FilterExpression);
    // named arguments leave no positional default behind
    let e = parse_error(&env, "{{ a|default(x: 1) }}");
    assert!(
        e.message().contains("Node \"0\" does not exist"),
        "{}",
        e.message()
    );
}

#[test]
fn defined_test_restrictions() {
    let env = env();
    let e = parse_error(&env, "{{ (1 + 2) is defined }}");
    assert_eq!(
        e.message(),
        "The \"defined\" test only works with simple variables in \"index\" at line 1."
    );
    let m = module(&env, "{{ a.b.c is defined }}");
    let test = first_expr(&m);
    let mut node = child(test, "node");
    while node.kind() == K::GetAttrExpression {
        assert!(node.flag("ignore_strict_check"));
        assert!(!node.flag("optimizable"));
        node = child(node, "node");
    }
}
