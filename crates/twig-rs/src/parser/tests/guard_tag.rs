//! Port of `tests/TokenParser/GuardTokenParserTest.php`, plus the tag's branches.

use super::helpers::*;
use crate::ast::NodeKind;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// PHP registers a callback that throws a `SyntaxError`; the guard treats that as
/// "does not exist". Rust callbacks cannot fail, so "unknown" is `None`.
#[test]
fn undefined_handlers_are_consulted_and_tolerated() {
    let mut env = plain_env();
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = calls.clone();
    env.register_undefined_function_callback(move |_| {
        counter.fetch_add(1, Ordering::SeqCst);
        None
    });
    let m = module(&env, "{% guard function boom %}{% endguard %}");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(body0(&m).kind(), NodeKind::Nodes);
}

fn guard_env() -> crate::env::Environment {
    let mut env = plain_env();
    ensure(&mut env, &["upper"], &["max"], &["empty"]);
    env
}

/// What the guard keeps: its text children, or nothing.
fn kept(code: &str) -> Vec<String> {
    let m = module(&guard_env(), code);
    let mut texts = Vec::new();
    collect_text(body0(&m), &mut texts);
    texts
}

fn collect_text(node: &crate::ast::Node, out: &mut Vec<String>) {
    if node.kind() == NodeKind::TextNode {
        out.push(
            node.attr("data")
                .and_then(|a| a.as_str())
                .unwrap_or("")
                .to_owned(),
        );
    }
    for (_, c) in node.children() {
        collect_text(c, out);
    }
}

#[test]
fn guard_keeps_the_body_of_an_existing_callable() {
    for kind_and_name in ["function max", "filter upper", "test empty"] {
        let code = format!("{{% guard {kind_and_name} %}}yes{{% else %}}no{{% endguard %}}");
        assert_eq!(kept(&code), vec!["yes"], "{kind_and_name}");
    }
}

#[test]
fn guard_keeps_the_else_branch_of_a_missing_callable() {
    for kind_and_name in ["function nope", "filter nope", "test nope"] {
        let code = format!("{{% guard {kind_and_name} %}}yes{{% else %}}no{{% endguard %}}");
        assert_eq!(kept(&code), vec!["no"], "{kind_and_name}");
    }
}

#[test]
fn guard_discards_a_missing_body_without_else() {
    assert!(kept("{% guard function nope %}{{ nope() }}{% endguard %}").is_empty());
    assert!(kept("{% guard filter nope %}{{ 1|nope }}{% endguard %}").is_empty());
}

#[test]
fn guard_ignores_unknown_callables_in_a_discarded_else() {
    assert_eq!(
        kept(
            "{% guard function max %}yes{% else %}{{ nope() }}{{ 1|nope }}{{ 1 is nope }}{% endguard %}"
        ),
        vec!["yes"]
    );
}

#[test]
fn unknown_callables_outside_a_guard_still_fail() {
    let e = parse_error(
        &guard_env(),
        "{% guard function max %}{% endguard %}{{ nope() }}",
    );
    assert_eq!(
        e.message(),
        "Unknown \"nope\" function in \"index\" at line 1."
    );
}

#[test]
fn guard_supports_two_word_tests() {
    let mut env = guard_env();
    ensure(&mut env, &[], &[], &["empty element"]);
    let m = module(
        &env,
        "{% guard test empty element %}yes{% else %}no{% endguard %}",
    );
    let mut texts = Vec::new();
    collect_text(body0(&m), &mut texts);
    assert_eq!(texts, vec!["yes"]);
}

#[test]
fn guard_type_must_be_known() {
    let e = parse_error(&guard_env(), "{% guard tag foo %}{% endguard %}");
    assert_eq!(
        e.message(),
        "Supported guard types are function, filter and test, \"tag\" given in \"index\" at line 1."
    );
}

#[test]
fn guard_requires_an_end_tag() {
    let e = parse_error(&guard_env(), "{% guard function max %}yes");
    assert!(e.is_syntax());
}
