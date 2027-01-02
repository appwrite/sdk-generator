//! Port of `tests/ExpressionParserTest.php` (parse-time tests).

use super::helpers::*;
use crate::ast::{Attr, Node, NodeKind as K, expr};
use crate::env::Environment;

fn constant(v: impl Into<Attr>) -> Node {
    expr::constant(v, 1)
}

fn var(name: &str) -> Node {
    expr::context_variable(name, 1)
}

fn array(pairs: Vec<(Node, Node)>) -> Node {
    let mut a = expr::array_expression(1);
    for (k, v) in pairs {
        expr::array_add_element(&mut a, v, Some(k));
    }
    a
}

fn concat(l: Node, r: Node) -> Node {
    expr::binary(K::ConcatBinary, l, r, 1).unwrap()
}

#[test]
fn can_only_assign_to_names() {
    let env = plain_env();
    let rows = [
        "{% set false = \"foo\" %}",
        "{% set FALSE = \"foo\" %}",
        "{% set true = \"foo\" %}",
        "{% set TRUE = \"foo\" %}",
        "{% set none = \"foo\" %}",
        "{% set NONE = \"foo\" %}",
        "{% set null = \"foo\" %}",
        "{% set NULL = \"foo\" %}",
        "{% set 3 = \"foo\" %}",
        "{% set 1 + 2 = \"foo\" %}",
        "{% set \"bar\" = \"foo\" %}",
        "{% set %}{% endset %}",
    ];
    for template in rows {
        assert!(parse_error(&env, template).is_syntax(), "{template}");
    }
}

#[test]
fn sequence_expression() {
    let env = plain_env();
    let c = |v: i64| constant(v);
    let s = constant;
    let spread = |n: Node| expr::unary(K::SpreadUnary, n, 1);
    let rows: Vec<(&str, Node)> = vec![
        ("{{ [1, 2] }}", array(vec![(c(0), c(1)), (c(1), c(2))])),
        ("{{ [1, 2, ] }}", array(vec![(c(0), c(1)), (c(1), c(2))])),
        (
            "{{ {\"a\": \"b\", \"b\": \"c\"} }}",
            array(vec![(s("a"), s("b")), (s("b"), s("c"))]),
        ),
        (
            "{{ {\"a\": \"b\", \"b\": \"c\", } }}",
            array(vec![(s("a"), s("b")), (s("b"), s("c"))]),
        ),
        (
            "{{ [1, {\"a\": \"b\", \"b\": \"c\"}] }}",
            array(vec![
                (c(0), c(1)),
                (c(1), array(vec![(s("a"), s("b")), (s("b"), s("c"))])),
            ]),
        ),
        (
            "{{ {\"a\": [1, 2], \"b\": \"c\"} }}",
            array(vec![
                (s("a"), array(vec![(c(0), c(1)), (c(1), c(2))])),
                (s("b"), s("c")),
            ]),
        ),
        (
            "{{ {a, b} }}",
            array(vec![(s("a"), var("a")), (s("b"), var("b"))]),
        ),
        (
            "{{ [1, 2, ...foo] }}",
            array(vec![(c(0), c(1)), (c(1), c(2)), (c(2), spread(var("foo")))]),
        ),
        (
            "{{ {\"a\": \"b\", \"b\": \"c\", ...otherLetters} }}",
            array(vec![
                (s("a"), s("b")),
                (s("b"), s("c")),
                (c(0), spread(var("otherLetters"))),
            ]),
        ),
    ];
    for (template, expected) in rows {
        let m = module(&env, template);
        assert_same_ast(first_expr(&m), &expected, template);
    }
}

#[test]
fn sequence_syntax_errors() {
    let env = plain_env();
    for template in [
        "{{ [1, \"a\": \"b\"] }}",
        "{{ {\"a\": \"b\", 2} }}",
        "{{ {\"a\"} }}",
    ] {
        assert!(parse_error(&env, template).is_syntax(), "{template}");
    }
}

#[test]
fn misplaced_spread_is_a_syntax_error() {
    let env = plain_env();
    let rows = [
        "{{ ...foo }}",
        "{{ (...foo) }}",
        "{{ -...foo }}",
        "{{ 1 + ...foo }}",
        "{% set bar = ...foo %}",
        "{% do ...foo %}",
        "{% with ...foo %}{% endwith %}",
        "{{ (bar => ...foo)(1) }}",
        "{{ [(...foo)] }}",
        "{{ [1, -...foo] }}",
        "{{ {a: ...foo} }}",
        "{{ {(...foo): 1} }}",
        "{{ bar(-...foo) }}",
        "{{ bar(a: ...foo) }}",
        "{{ bar(a = ...foo) }}",
    ];
    for template in rows {
        let e = parse_error(&env, template);
        assert_eq!(
            e.message(),
            "The spread operator can only be used on sequence elements, mapping elements, and call arguments in \"index\" at line 1.",
            "{template}"
        );
    }
}

#[test]
fn string_expression_does_not_concatenate_two_consecutive_strings() {
    let e = parse_error(&unoptimized_env(), "{{ \"a\" \"b\" }}");
    assert!(e.is_syntax());
}

#[test]
fn string_expression() {
    let env = unoptimized_env();
    let s = constant;
    let inner = concat(concat(s("foo "), var("bar")), s(" baz"));
    let rows: Vec<(&str, Node)> = vec![
        ("{{ \"foo #{bar}\" }}", concat(s("foo "), var("bar"))),
        ("{{ \"foo #{bar} baz\" }}", inner.clone()),
        (
            "{{ \"foo #{\"foo #{bar} baz\"} baz\" }}",
            concat(concat(s("foo "), inner), s(" baz")),
        ),
    ];
    for (template, expected) in rows {
        let m = module(&env, template);
        assert_same_ast(first_expr(&m), &expected, template);
    }
}

#[test]
fn sequence_destructuring_uses_assignment_targets() {
    let m = module(&plain_env(), "{{ ([first, , third] = values) }}");
    let node = first_expr(&m);
    assert_eq!(node.kind(), K::SequenceDestructuringSetBinary);
    let pairs = expr::array_pairs(child(node, "left"));
    assert_eq!(pairs[0].1.kind(), K::AssignContextVariable);
    assert_eq!(pairs[0].1.name_attr(), Some("first"));
    assert_eq!(pairs[1].1.kind(), K::EmptyExpression);
    assert_eq!(pairs[2].1.kind(), K::AssignContextVariable);
    assert_eq!(pairs[2].1.name_attr(), Some("third"));
}

#[test]
fn object_destructuring_uses_assignment_targets() {
    let m = module(&plain_env(), "{{ ({name: user_name} = user) }}");
    let node = first_expr(&m);
    assert_eq!(node.kind(), K::ObjectDestructuringSetBinary);
    let pairs = expr::array_pairs(child(node, "left"));
    assert_eq!(pairs[0].0.kind(), K::ConstantExpression);
    assert_eq!(pairs[0].0.attr("value"), Some(&Attr::Str("name".into())));
    assert_eq!(pairs[0].1.kind(), K::AssignContextVariable);
    assert_eq!(pairs[0].1.name_attr(), Some("user_name"));
}

#[test]
fn empty_destructuring_throws() {
    let env = plain_env();
    for template in [
        "{% do [] = values %}",
        "{% do {} = values %}",
        "{% do [,] = values %}",
        "{% do [,,] = values %}",
    ] {
        let e = parse_error(&env, template);
        assert_eq!(
            e.message(),
            "Cannot destructure to an empty list of variables in \"index\" at line 1.",
            "{template}"
        );
    }
}

/// PHP rejects `[1,,2]` when compiling ("Empty array elements are only allowed in destructuring
/// assignments"); the parser keeps the empty expression.
#[test]
fn empty_sequence_elements_survive_parsing() {
    let m = module(&plain_env(), "{{ [1,,2] }}");
    let values: Vec<K> = expr::array_pairs(first_expr(&m))
        .iter()
        .map(|(_, v)| v.kind())
        .collect();
    assert_eq!(
        values,
        vec![
            K::ConstantExpression,
            K::EmptyExpression,
            K::ConstantExpression
        ]
    );
}

#[test]
fn macro_definition_does_not_support_non_name_variable_name() {
    let e = parse_error(&plain_env(), "{% macro foo(\"a\") %}{% endmacro %}");
    assert_eq!(
        e.message(),
        "An argument must be a name. Unexpected token \"string\" of value \"a\" (\"name\" expected) in \"index\" at line 1 column 14."
    );
}

#[test]
fn macro_definition_does_not_support_non_constant_default_values() {
    let env = plain_env();
    for template in [
        "{% macro foo(name = \"a #{foo} a\") %}{% endmacro %}",
        "{% macro foo(name = [[\"b\", \"a #{foo} a\"]]) %}{% endmacro %}",
    ] {
        let e = parse_error(&env, template);
        assert_eq!(
            e.message(),
            "A default value for an argument must be a constant (a boolean, a string, a number, a sequence, or a mapping) in \"index\" at line 1.",
            "{template}"
        );
    }
}

#[test]
fn macro_definition_supports_constant_default_values() {
    let env = plain_env();
    for default in [
        "\"aa\"",
        "12",
        "true",
        "[\"a\"]",
        "[[\"a\"]]",
        "{a: \"a\"}",
        "{a: {b: \"a\"}}",
    ] {
        let template = format!("{{% macro foo(name = {default}) %}}{{% endmacro %}}");
        assert!(parse_named(&env, &template, "index").is_ok(), "{template}");
    }
}

#[test]
fn unknown_callables_report_suggestions() {
    let env = Environment::new();
    // the PHP tests only match a prefix of the message; the full text is asserted here
    let rows = [
        (
            "{{ cycl() }}",
            "Unknown \"cycl\" function. Did you mean \"cycle\" in \"index\" at line 1?",
        ),
        (
            "{{ foobar() }}",
            "Unknown \"foobar\" function in \"index\" at line 1.",
        ),
        (
            "{{ 1|lowe }}",
            "Unknown \"lowe\" filter. Did you mean \"lower\" in \"index\" at line 1?",
        ),
        (
            "{{ 1|foobar }}",
            "Unknown \"foobar\" filter in \"index\" at line 1.",
        ),
        (
            "{{ 1 is nul }}",
            "Unknown \"nul\" test. Did you mean \"null\" in \"index\" at line 1?",
        ),
        (
            "{{ 1 is foobar }}",
            "Unknown \"foobar\" test in \"index\" at line 1.",
        ),
    ];
    for (template, expected) in rows {
        let e = parse_error(&env, template);
        assert_eq!(e.message(), expected, "{template}");
        assert_eq!(e.template_name(), Some("index"));
        assert_eq!(e.template_line(), Some(1));
    }
}
