//! Precedence deprecations, argument extraction and the small parser helpers.

use super::helpers::*;
use crate::ast::{Node, NodeKind as K, expr};
use crate::env::Environment;
use crate::parser::{Param, Parser, extract_arguments, is_name};
use crate::source::Source;

fn env() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &["abs", "upper"], &["max"], &["odd"]);
    env
}

#[test]
fn precedence_change_deprecations() {
    let rows: [(&str, &[&str]); 5] = [
        ("-1|abs", &["|"]),
        ("(-1)|abs", &[]),
        ("-(1|abs)", &[]),
        ("1 + 2|abs", &[]),
        ("a ?? b|abs", &[]),
    ];
    for (template, operators) in rows {
        let found = deprecations(&env(), &format!("{{{{ {template} }}}}"));
        let expected: Vec<String> = operators
            .iter()
            .map(|op| {
                format!(
                    "Since twig/twig 3.21: As the \"{op}\" infix operator will change its precedence in the next major version, add explicit parentheses to avoid behavior change in \"index\" at line 1."
                )
            })
            .collect();
        assert_eq!(found, expected, "{template}");
    }
}

fn arguments(items: &[(&str, &str)]) -> Node {
    let children = items
        .iter()
        .map(|(k, v)| ((*k).to_owned(), expr::constant(*v, 1)))
        .collect();
    Node::new(K::Nodes, children, vec![], 0)
}

const PARAMS: [Param; 3] = [
    Param {
        name: "needle",
        optional: false,
    },
    Param {
        name: "caseSensitive",
        optional: true,
    },
    Param {
        name: "maxLength",
        optional: true,
    },
];

fn extract(items: &[(&str, &str)]) -> Result<Vec<String>, String> {
    let env = Environment::new();
    let stream = env.tokenize(&Source::new("", "index")).unwrap();
    let parser = Parser::new(&env, stream);
    extract_arguments("find", &PARAMS, &arguments(items), 3, &parser)
        .map(|nodes| {
            nodes
                .iter()
                .map(|n| match n.attr("value") {
                    Some(a) => a.as_str().unwrap_or("null").to_owned(),
                    None => "?".to_owned(),
                })
                .collect()
        })
        .map_err(|e| e.message())
}

#[test]
fn extract_arguments_positional() {
    assert_eq!(extract(&[("0", "a")]), Ok(vec!["a".to_owned()]));
    assert_eq!(
        extract(&[("0", "a"), ("1", "b")]),
        Ok(vec!["a".to_owned(), "b".to_owned()])
    );
    assert_eq!(
        extract(&[]),
        Err("Value for argument \"needle\" is required for function \"find\" in \"index\" at line 3.".to_owned())
    );
}

#[test]
fn extract_arguments_named() {
    assert_eq!(
        extract(&[("0", "a"), ("max_length", "m")]),
        Ok(vec!["a".to_owned(), "null".to_owned(), "m".to_owned()])
    );
    assert_eq!(
        extract(&[("maxLength", "m"), ("needle", "n")]),
        Ok(vec!["n".to_owned(), "null".to_owned(), "m".to_owned()])
    );
    assert_eq!(
        extract(&[("case_sensitive", "c"), ("needle", "n")]),
        Ok(vec!["n".to_owned(), "c".to_owned()])
    );
}

#[test]
fn extract_arguments_errors() {
    let rows = [
        (
            vec![("needle", "n"), ("0", "a")],
            "Positional arguments cannot be used after named arguments for function \"find\" in \"index\" at line 3.",
        ),
        (
            vec![("case_sensitive", "c")],
            "Value for argument \"needle\" is required for function \"find\" in \"index\" at line 3.",
        ),
        (
            vec![("0", "a"), ("needle", "n")],
            "Argument \"needle\" is defined twice for function \"find\" in \"index\" at line 3.",
        ),
        (
            vec![("0", "a"), ("foo", "x"), ("bar", "y")],
            "Unknown arguments \"foo\", \"bar\" for function \"find(needle, case_sensitive, max_length)\" in \"index\" at line 1.",
        ),
        (
            vec![("0", "a"), ("foo", "x")],
            "Unknown argument \"foo\" for function \"find(needle, case_sensitive, max_length)\" in \"index\" at line 1.",
        ),
    ];
    for (items, expected) in rows {
        assert_eq!(extract(&items), Err(expected.to_owned()), "{items:?}");
    }
}

#[test]
fn name_helpers() {
    for name in ["a", "_a", "a1", "é", "A_b"] {
        assert!(is_name(name), "{name}");
    }
    for name in ["", "1a", "a-b", "a b", "-"] {
        assert!(!is_name(name), "{name:?}");
    }
    assert!(crate::parser::util::starts_with_name("not"));
    assert!(crate::parser::util::starts_with_name("é"));
    assert!(!crate::parser::util::starts_with_name("1x"));
    assert!(!crate::parser::util::starts_with_name(""));
}

#[test]
fn parser_accessors_and_state() {
    let env = env();
    let stream = env.tokenize(&Source::new("{{ a }}", "index")).unwrap();
    let mut parser = Parser::new(&env, stream);
    assert_eq!(parser.stream().source().name(), "index");
    assert!(
        parser
            .current_token()
            .test_type(crate::token::TokenType::VarStart)
    );
    assert!(!parser.should_ignore_unknown_callables());
    assert!(parser.is_main_scope());
    assert!(!parser.has_inheritance());
    parser.push_local_scope();
    assert!(!parser.is_main_scope());
    parser.pop_local_scope();
    parser.push_block_stack("b");
    assert_eq!(parser.peek_block_stack(), Some("b"));
    parser.pop_block_stack();
    assert_eq!(parser.peek_block_stack(), None);
    parser.add_imported_symbol("template", "m", None, None);
    assert!(parser.imported_symbol("template", "m").is_some());
    assert!(parser.imported_symbol("template", "x").is_none());
    parser.set_parent(expr::constant("a", 1), true).unwrap();
    assert!(parser.has_inheritance());
    let e = parser.set_parent(expr::constant("b", 1), true).unwrap_err();
    assert_eq!(
        e.message(),
        "Multiple extends tags are forbidden in \"index\" at line 1."
    );
    assert!(parser.environment().filter("abs").is_some());
}
