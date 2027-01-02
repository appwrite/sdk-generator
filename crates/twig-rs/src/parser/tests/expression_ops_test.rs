//! Port of the callable, operator and binding-power tests of `ExpressionParserTest.php`.

use super::helpers::*;
use crate::ast::{Attr, NodeKind as K};
use crate::env::{Environment, Extension, Filter, Function, Test};
use crate::parser::operators::{ExpressionParser, ExpressionParsers, unary::UnaryOperatorParser};

fn dynamic_callable(attr: Option<&Attr>) -> (String, String, Vec<String>) {
    let (name, dynamic, args) = match attr {
        Some(Attr::Function(f)) => (f.name(), f.dynamic_name(), f.arguments()),
        Some(Attr::Filter(f)) => (f.name(), f.dynamic_name(), f.arguments()),
        Some(Attr::Test(t)) => (t.name(), t.dynamic_name(), t.arguments()),
        other => panic!("not a callable: {other:?}"),
    };
    (name.to_owned(), dynamic.to_owned(), args.to_vec())
}

/// The PHP tests assert the compiled call `getFunction('*_foo_*_bar')->getCallable()("foo", "bar", "a")`;
/// the parser-level equivalent is the callable bound to the captured wildcard parts.
#[test]
fn dynamic_callables_capture_the_wildcard_arguments() {
    let mut env = plain_env();
    env.add_function(Function::new("*_foo_*_bar"));
    env.add_filter(Filter::new("*_foo_*_bar"));
    env.add_test(Test::new("*_foo_*_bar"));
    for (template, kind) in [
        ("{{ foo_foo_bar_bar(\"a\") }}", K::FunctionExpression),
        ("{{ \"a\"|foo_foo_bar_bar }}", K::FilterExpression),
        ("{{ \"a\" is foo_foo_bar_bar }}", K::TestExpression),
    ] {
        let node = module(&env, template);
        let node = first_expr(&node);
        assert_eq!(node.kind(), kind, "{template}");
        let (name, dynamic, args) = dynamic_callable(node.attr("twig_callable"));
        assert_eq!(name, "foo_foo_bar_bar", "{template}");
        assert_eq!(dynamic, "*_foo_*_bar", "{template}");
        assert_eq!(args, vec!["foo", "bar"], "{template}");
    }
}

#[test]
fn callables_with_a_custom_node_class() {
    let mut env = plain_env();
    env.add_function(Function::new("foo").node_class(K::EnumFunction));
    env.add_filter(Filter::new("foo").node_class(K::RawFilter));
    env.add_test(Test::new("foo").node_class(K::SameasTest));
    for (template, kind) in [
        ("{{ foo('Foo') }}", K::EnumFunction),
        ("{{ 1|foo }}", K::RawFilter),
        ("{{ 1 is foo(2) }}", K::SameasTest),
    ] {
        let m = parse_named(&env, template, "index");
        let m = m.unwrap_or_else(|e| panic!("{template}: {}", e.message()));
        assert_eq!(first_expr(&m).kind(), kind, "{template}");
    }
}

#[test]
fn two_word_test_has_precedence_over_its_first_word() {
    let mut env = plain_env();
    ensure(&mut env, &[], &[], &["empty"]);
    env.add_test(Test::new("empty element"));
    let m = module(&env, "{{ 1 is empty element }}");
    let (name, _, _) = dynamic_callable(first_expr(&m).attr("twig_callable"));
    assert_eq!(name, "empty element");
    let m = module(&env, "{{ 1 is empty }}");
    let (name, _, _) = dynamic_callable(first_expr(&m).attr("twig_callable"));
    assert_eq!(name, "empty");
}

struct BangExtension;

impl Extension for BangExtension {
    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        vec![ExpressionParser::prefix(UnaryOperatorParser::new(
            K::NotUnary,
            "!",
            50,
        ))]
    }
}

#[test]
fn unary_precedence_change() {
    let mut env = plain_env();
    env.add_extension(BangExtension).unwrap();
    let m = module(&env, "{{ !false ? \"OK\" : \"KO\" }}");
    let node = first_expr(&m);
    assert_eq!(node.kind(), K::ConditionalTernary);
    assert_eq!(child(node, "test").kind(), K::NotUnary);
}

fn math(e: &str, php: &str) -> (String, String) {
    (format!("{{{{ {e} }}}}"), format!("{{{{ {php} }}}}"))
}

fn binding_power_rows() -> Vec<(String, String, String)> {
    let mut rows = Vec::new();
    let mut add = |name: String, (a, b): (String, String)| rows.push((name, a, b));
    for op1 in ["*", "/", "//", "%"] {
        for op2 in ["+", "-"] {
            add(
                format!("{op1} vs {op2}"),
                math(
                    &format!("12 {op1} 6 {op2} 3"),
                    &format!("(12 {op1} 6) {op2} 3"),
                ),
            );
            add(
                format!("{op2} vs {op1}"),
                math(
                    &format!("12 {op2} 6 {op1} 3"),
                    &format!("12 {op2} (6 {op1} 3)"),
                ),
            );
        }
    }
    for op1 in ["+", "-", "*", "/", "//", "%"] {
        for op2 in ["==", "!=", "<=>", "<", ">", ">=", "<="] {
            add(
                format!("{op1} vs {op2}"),
                math(
                    &format!("12 {op1} 6 {op2} 3"),
                    &format!("(12 {op1} 6) {op2} 3"),
                ),
            );
        }
    }
    add(
        "+ vs not in".into(),
        math("1 + 2 not in [3, 4]", "(1 + 2) not in [3, 4]"),
    );
    add(
        "+ vs in".into(),
        math("1 + 2 in [3, 4]", "(1 + 2) in [3, 4]"),
    );
    add(
        "+ vs matches".into(),
        math("1 + 2 matches \"/^3$/\"", "(1 + 2) matches \"/^3$/\""),
    );
    add(
        "~ vs starts with".into(),
        math(
            "\"a\" ~ \"b\" starts with \"a\"",
            "(\"a\" ~ \"b\") starts with \"a\"",
        ),
    );
    add(
        "~ vs ends with".into(),
        math(
            "\"a\" ~ \"b\" ends with \"b\"",
            "(\"a\" ~ \"b\") ends with \"b\"",
        ),
    );
    add(
        "[] vs unary -".into(),
        math("-a[\"b\"] + 3", "-(a[\"b\"]) + 3"),
    );
    add(
        "[] vs unary - (multiple levels)".into(),
        math("-a[\"c\"][\"d\"]", "-((a[\"c\"])[\"d\"])"),
    );
    add(". vs unary -".into(), math("-a.b", "-(a.b)"));
    add(
        ". vs unary - (multiple levels)".into(),
        math("-a.c.d", "-((a.c).d)"),
    );
    add(
        ". [] vs unary -".into(),
        math("-a.c[\"d\"]", "-((a.c)[\"d\"])"),
    );
    add(
        "[] . vs unary -".into(),
        math("-a[\"c\"].d", "-((a[\"c\"]).d)"),
    );
    add(
        "() vs unary -".into(),
        math("-random(1, 1) + 3", "-(random(1, 1)) + 3"),
    );
    add("+ vs |".into(), math("10 + 2|length", "10 + (2|length)"));
    let stmt = |a: &str, b: &str| {
        (
            format!("{{% do {a} %}}{{{{ c }}}}"),
            format!("{{% do {b} %}}{{{{ c }}}}"),
        )
    };
    add("= same as literal".into(), stmt("c = \"a\"", "c = (\"a\")"));
    add("= stronger than .".into(), stmt("c = a.b", "c = (a.b)"));
    add(
        "= stronger than math".into(),
        stmt("c = 1 + 3", "c = (1 + 3)"),
    );
    add(
        "= stronger than logical".into(),
        stmt("c = false or true", "c = (false or true)"),
    );
    add(
        "= stronger than ternary".into(),
        stmt("c = 4 ? 0 : -1", "c = (4 ? 0 : -1)"),
    );
    rows
}

/// PHP renders both templates and compares the output; without a runtime the
/// equivalent is that both spellings parse to the same tree.
#[test]
fn binding_power() {
    let mut env = Environment::new();
    ensure(&mut env, &["length"], &["random"], &[]);
    for (name, expression, expected) in binding_power_rows() {
        let (a, b) = (module(&env, &expression), module(&env, &expected));
        assert_same_ast(&a, &b, &format!("{name}: {expression}"));
    }
}

#[test]
fn binding_power_distinguishes_different_groupings() {
    let env = Environment::new();
    let a = module(&env, "{{ 12 * 6 + 3 }}");
    let b = module(&env, "{{ 12 * (6 + 3) }}");
    assert_ne!(dump_flat(&a), dump_flat(&b));
}

#[test]
fn literal_expression_parser_has_no_operator_tokens() {
    let env = Environment::new();
    let literal = env.expression_parsers().literal().unwrap();
    assert!(literal.operator_tokens().is_empty());
    assert_eq!(literal.name(), "literal");
}

#[test]
fn expression_parser_operator_tokens_default_to_name_and_aliases() {
    let env = Environment::new();
    let parsers: &ExpressionParsers = env.expression_parsers();
    let mut seen = 0;
    for p in parsers.iter() {
        let (name, aliases) = match p {
            ExpressionParser::Prefix(p) => (p.name().to_owned(), p.aliases()),
            ExpressionParser::Infix(p) => (p.name().to_owned(), p.aliases()),
        };
        if name == "literal" {
            continue;
        }
        let mut expected = vec![name];
        expected.extend(aliases);
        assert_eq!(p.operator_tokens(), expected, "{}", p.class_name());
        seen += 1;
    }
    assert!(seen > 20, "only {seen} operators registered");
}

#[test]
fn literal_is_not_registered_as_operator() {
    let env = Environment::new();
    assert!(env.expression_parsers().prefix("literal").is_none());
    assert!(env.expression_parsers().infix("literal").is_none());
}

#[test]
fn null_safe_operator_marks_the_attribute_chain() {
    let env = Environment::new();
    let e = parse_expr(&env, "foo?.bar.baz?.qux.corge");
    let mut flags = Vec::new();
    let mut node = &e;
    while node.kind() == K::GetAttrExpression {
        flags.push(node.flag("null_safe"));
        node = child(node, "node");
    }
    assert_eq!(flags, vec![false, true, false, true]);
    assert_eq!(node.kind(), K::ContextVariable);
}
