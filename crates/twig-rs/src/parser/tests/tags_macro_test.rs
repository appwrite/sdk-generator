//! Macro definitions and macro calls: success shapes and error messages.

use super::helpers::*;
use crate::ast::{Attr, NodeKind as K, expr};
use crate::env::Environment;

fn env() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &["upper"], &["max"], &[]);
    env
}

#[track_caller]
fn assert_errors(rows: &[(&str, &str)]) {
    for (template, expected) in rows {
        assert_eq!(
            &parse_error(&env(), template).message(),
            expected,
            "{template}"
        );
    }
}

#[test]
fn macro_definition_errors() {
    assert_errors(&[
        (
            "{% macro foo(a b) %}{% endmacro %}",
            "Arguments must be separated by a comma. Unexpected token \"name\" of value \"b\" (\"punctuation\" expected with value \",\") in \"index\" at line 1 column 16.",
        ),
        (
            "{% macro foo a %}{% endmacro %}",
            "A list of arguments must begin with an opening parenthesis. Unexpected token \"name\" of value \"a\" (\"operator\" expected with value \"(\") in \"index\" at line 1 column 14.",
        ),
        (
            "{% macro foo(a) %}x{% endmacro bar %}",
            "Expected endmacro for macro \"foo\" (but \"bar\" given) in \"index\" at line 1.",
        ),
        (
            "{% macro foo(...args = 1) %}{% endmacro %}",
            "The variadic argument \"args\" in macro \"foo\" cannot have a default value in \"index\" at line 1.",
        ),
        (
            "{% macro foo(...args, b) %}{% endmacro %}",
            "The variadic argument \"args\" in macro \"foo\" must be the last one in \"index\" at line 1.",
        ),
        (
            "{% macro foo(...1) %}{% endmacro %}",
            "A variadic argument must be a name. Unexpected token \"number\" of value \"1\" (\"name\" expected) in \"index\" at line 1 column 17.",
        ),
    ]);
}

#[test]
fn macro_definition_forms() {
    for template in [
        "{% macro foo() %}{% endmacro %}",
        "{% macro foo(a, b = 1,) %}{% endmacro %}",
        "{% macro foo(a, ...rest) %}{% endmacro %}",
        "{% macro foo(a = -1, b = +2, c = [1, {x: 'y'}]) %}{% endmacro foo %}",
        "{% macro foo(...rest,) %}{% endmacro %}",
    ] {
        let m = module(&env(), template);
        assert_eq!(
            child(child(&m, "macros"), "foo").kind(),
            K::MacroNode,
            "{template}"
        );
    }
    let m = module(&env(), "{% macro foo(a, ...rest) %}{% endmacro %}");
    assert_eq!(
        child(child(&m, "macros"), "foo").attr("variadic_name"),
        Some(&Attr::Str("rest".into()))
    );
}

#[test]
fn macro_call_arguments_keep_their_names() {
    let m = module(
        &env(),
        "{% import _self as m %}{% from _self import f %}{{ m.foo(1, 'x', a: 2) }}{{ f(1, b: 3) }}",
    );
    for (index, names) in [("2", vec!["0", "1", "a"]), ("3", vec!["0", "b"])] {
        let call = child(child(body0(&m), index), "expr");
        assert_eq!(call.kind(), K::MacroReferenceExpression, "{index}");
        let args = child(call, "arguments");
        let keys: Vec<String> = expr::array_pairs(args)
            .iter()
            .map(|(k, _)| match k.attr("value").or_else(|| k.attr("name")) {
                Some(Attr::Str(s)) => s.clone(),
                Some(Attr::Int(i)) => i.to_string(),
                other => panic!("unexpected key {other:?}"),
            })
            .collect();
        assert_eq!(keys, names, "{index}");
    }
}

#[test]
fn argument_list_errors() {
    assert_errors(&[
        (
            "{{ max 1 }}",
            "Unexpected token \"number\" of value \"1\" (\"end of print statement\" expected) in \"index\" at line 1 column 8.",
        ),
        ("{{ max(1 }}", "Unclosed \"(\" in \"index\" at line 1."),
    ]);
}
