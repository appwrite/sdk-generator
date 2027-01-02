//! Edge cases of the core tag parsers (success shapes and error messages).

use super::helpers::*;
use crate::ast::{Attr, Node, NodeKind as K};
use crate::env::Environment;
use crate::parser::tags::SandboxTokenParser;

fn env() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &["upper", "lower", "escape"], &["max"], &[]);
    env
}

fn kinds(node: &Node) -> Vec<K> {
    node.children().iter().map(|(_, c)| c.kind()).collect()
}

fn msg(code: &str) -> String {
    parse_error(&env(), code).message()
}

#[track_caller]
fn assert_errors(rows: &[(&str, &str)]) {
    for (template, expected) in rows {
        assert_eq!(&msg(template), expected, "{template}");
    }
}

#[test]
fn apply_builds_a_capture_and_a_filtered_print() {
    let m = module(&env(), "{% apply lower|upper %}{{ x }}{% endapply %}");
    let nodes = body0(&m);
    assert_eq!(kinds(nodes), vec![K::SetNode, K::PrintNode]);
    assert_eq!(child(nodes, "0").kind(), K::SetNode);
    assert_eq!(child(child(nodes, "0"), "values").kind(), K::CaptureNode);
    let filter = child(child(nodes, "1"), "expr");
    assert_eq!(filter.kind(), K::FilterExpression);
    assert_eq!(
        child(filter, "filter").attr("value"),
        Some(&Attr::Str("upper".into()))
    );
    assert_eq!(
        child(child(filter, "node"), "filter").attr("value"),
        Some(&Attr::Str("lower".into()))
    );
}

#[test]
fn autoescape_strategies() {
    let rows = [
        (
            "{% autoescape %}x{% endautoescape %}",
            Attr::Str("html".into()),
        ),
        (
            "{% autoescape 'js' %}x{% endautoescape %}",
            Attr::Str("js".into()),
        ),
        (
            "{% autoescape false %}x{% endautoescape %}",
            Attr::Bool(false),
        ),
    ];
    for (template, expected) in rows {
        let m = module(&env(), template);
        assert_eq!(body0(&m).kind(), K::AutoEscapeNode, "{template}");
        assert_eq!(body0(&m).attr("value"), Some(&expected), "{template}");
    }
    assert_errors(&[(
        "{% autoescape foo %}x{% endautoescape %}",
        "An escaping strategy must be a string or false in \"index\" at line 1.",
    )]);
}

#[test]
fn deprecated_tag_options() {
    let m = module(
        &env(),
        "{% deprecated 'gone' package='acme/x' version='1.2' %}",
    );
    let node = body0(&m);
    assert_eq!(node.kind(), K::DeprecatedNode);
    assert_eq!(
        child(node, "package").attr("value"),
        Some(&Attr::Str("acme/x".into()))
    );
    assert_eq!(
        child(node, "version").attr("value"),
        Some(&Attr::Str("1.2".into()))
    );
    assert_errors(&[
        (
            "{% deprecated 'gone' foo='x' %}",
            "Unknown \"foo\" option in \"index\" at line 1.",
        ),
        (
            "{% deprecated 'gone' package 'x' %}",
            "Unexpected token \"string\" of value \"x\" (\"operator\" expected with value \"=\") in \"index\" at line 1 column 30.",
        ),
    ]);
}

#[test]
fn sandbox_tag_allows_only_includes() {
    let mut env = env();
    env.add_token_parser(SandboxTokenParser);
    let m = module(&env, "{% sandbox %}{% include 'a' %}{% endsandbox %}");
    assert_eq!(body0(&m).kind(), K::SandboxNode);
    assert!(child(body0(&m), "body").flag("sandboxed"));
    let m = module(
        &env,
        "{% sandbox %} {% include 'a' %} {% include 'b' %}{% endsandbox %}",
    );
    assert_eq!(body0(&m).kind(), K::SandboxNode);
    let found = deprecations(&env, "{% sandbox %}{% include 'a' %}{% endsandbox %}");
    assert_eq!(
        found,
        vec![
            "Since twig/twig 3.15: The \"sandbox\" tag is deprecated in \"index\" at line 1."
                .to_owned()
        ]
    );
    let e = parse_error(
        &env,
        "{% sandbox %}{% include 'a' %}{{ x }}{% endsandbox %}",
    );
    assert_eq!(
        e.message(),
        "Only \"include\" tags are allowed within a \"sandbox\" section in \"index\" at line 1."
    );
}

#[test]
fn use_tag_collects_traits() {
    let m = module(&env(), "{% use 'blocks' with a as b, c %}");
    let traits = child(&m, "traits");
    let t = child(traits, "0");
    assert_eq!(
        child(t, "template").attr("value"),
        Some(&Attr::Str("blocks".into()))
    );
    let targets = child(t, "targets");
    assert_eq!(
        child(targets, "a").attr("value"),
        Some(&Attr::Str("b".into()))
    );
    assert_eq!(
        child(targets, "c").attr("value"),
        Some(&Attr::Str("c".into()))
    );
    assert_errors(&[(
        "{% use foo %}",
        "The template references in a \"use\" statement must be a string in \"index\" at line 1.",
    )]);
}

#[test]
fn with_tag_variants() {
    for (template, has_vars, only) in [
        ("{% with %}x{% endwith %}", false, false),
        ("{% with {a: 1} %}x{% endwith %}", true, false),
        ("{% with {a: 1} only %}x{% endwith %}", true, true),
    ] {
        let m = module(&env(), template);
        let node = body0(&m);
        assert_eq!(node.kind(), K::WithNode, "{template}");
        assert_eq!(node.has_node("variables"), has_vars, "{template}");
        assert_eq!(node.flag("only"), only, "{template}");
    }
}

#[test]
fn include_and_embed_variants() {
    for template in [
        "{% include 'a' %}",
        "{% include 'a' ignore missing %}",
        "{% include 'a' with {x: 1} %}",
        "{% include 'a' with {x: 1} only %}",
        "{% include 'a' ignore missing with {x: 1} only %}",
    ] {
        let m = module(&env(), template);
        assert_eq!(body0(&m).kind(), K::IncludeNode, "{template}");
    }
    let m = module(&env(), "{% include 'a' ignore missing with {x: 1} only %}");
    assert!(body0(&m).flag("ignore_missing") && body0(&m).flag("only"));
    let m = module(
        &env(),
        "{% embed 'a' ignore missing with {x: 1} only %}{% endembed %}",
    );
    assert_eq!(body0(&m).kind(), K::EmbedNode);
    assert!(body0(&m).flag("ignore_missing") && body0(&m).flag("only"));
    assert!(parse_error(&env(), "{% include 'a' ignore %}").is_syntax());
}

#[test]
fn if_tag_branches_and_errors() {
    let m = module(
        &env(),
        "{% if a %}1{% elseif b %}2{% elseif c %}3{% else %}4{% endif %}",
    );
    let node = body0(&m);
    assert_eq!(node.kind(), K::IfNode);
    assert_eq!(child(node, "tests").len(), 6);
    assert!(node.has_node("else"));
    let m = module(&env(), "{% if a %}1{% endif %}");
    assert!(!body0(&m).has_node("else"));
    assert_errors(&[
        (
            "{% if a %}x",
            "Unexpected end of template in \"index\" at line 1.",
        ),
        (
            "{% if a %}{% endfor %}",
            "Unexpected \"endfor\" tag (expecting closing tag for the \"if\" tag defined near line 1) in \"index\" at line 1.",
        ),
        (
            "{% if %}",
            "Unexpected token \"end of statement block\" of value \"\" in \"index\" at line 1.",
        ),
    ]);
}

#[test]
fn set_tag_forms_and_errors() {
    let m = module(&env(), "{% set a, b = 1, 2 %}");
    assert!(!body0(&m).flag("capture"));
    assert_eq!(child(body0(&m), "names").len(), 2);
    let m = module(&env(), "{% set a %}{{ x }}{% endset %}");
    assert!(body0(&m).flag("capture"));
    assert_errors(&[
        (
            "{% set a, b = 1 %}",
            "When using set, you must have the same number of variables and assignments in \"index\" at line 1.",
        ),
        (
            "{% set a, b %}x{% endset %}",
            "When using set with a block, you cannot have a multi-target in \"index\" at line 1.",
        ),
        (
            "{% set 1 = 2 %}",
            "Only variables can be assigned to. Unexpected token \"number\" of value \"1\" (\"name\" expected) in \"index\" at line 1 column 8.",
        ),
    ]);
}

#[test]
fn for_tag_targets_and_errors() {
    let m = module(&env(), "{% for v in items %}x{% endfor %}");
    let node = body0(&m);
    assert_eq!(child(node, "key_target").name_attr(), Some("_key"));
    assert_eq!(child(node, "value_target").name_attr(), Some("v"));
    let m = module(&env(), "{% for k, v in items %}x{% else %}none{% endfor %}");
    let node = body0(&m);
    assert_eq!(child(node, "key_target").name_attr(), Some("k"));
    assert!(node.has_node("else"));
    assert_eq!(child(node, "else").kind(), K::ForElseNode);
    assert_errors(&[
        (
            "{% for v items %}{% endfor %}",
            "Unexpected token \"name\" of value \"items\" (\"operator\" expected with value \"in\") in \"index\" at line 1 column 10.",
        ),
        (
            "{% for 1 in items %}{% endfor %}",
            "Only variables can be assigned to. Unexpected token \"number\" of value \"1\" (\"name\" expected) in \"index\" at line 1 column 8.",
        ),
    ]);
}

#[test]
fn block_forms_and_errors() {
    let m = module(&env(), "{% block title 'x' %}");
    assert_eq!(body0(&m).kind(), K::BlockReferenceNode);
    assert!(child(child(child(&m, "blocks"), "title"), "0").has_node("body"));
    let m = module(&env(), "{% block a %}x{% endblock a %}");
    assert_eq!(body0(&m).kind(), K::BlockReferenceNode);
    assert_errors(&[
        (
            "{% block a %}x{% endblock b %}",
            "Expected endblock for block \"a\" (but \"b\" given) in \"index\" at line 1.",
        ),
        (
            "{% block a %}{% endblock %}{% block a %}{% endblock %}",
            "The block 'a' has already been defined line 1 in \"index\" at line 1.",
        ),
        (
            "{% block a %}x",
            "Unexpected token \"end of template\" (\"end of statement block\" expected) in \"index\" at line 1 column 15.",
        ),
    ]);
}

#[test]
fn do_and_flush() {
    let mut e = env();
    ensure(&mut e, &[], &[], &[]);
    let m = module(&e, "{% do 1 + 2 %}{% flush %}");
    assert_eq!(kinds(body0(&m)), vec![K::DoNode, K::FlushNode]);
    assert!(parse_error(&e, "{% flush 1 %}").is_syntax());
    assert!(parse_error(&e, "{% do %}").is_syntax());
}

#[test]
fn import_and_from_forms() {
    let m = module(
        &env(),
        "{% import 'm' as m %}{% from 'm' import a, b as c, a as d %}{{ c() }}",
    );
    assert_eq!(
        kinds(body0(&m)),
        vec![K::ImportNode, K::ImportNode, K::PrintNode]
    );
    assert_eq!(
        child(child(body0(&m), "2"), "expr").kind(),
        K::MacroReferenceExpression
    );
    assert_errors(&[
        (
            "{% import 'm' m %}",
            "Unexpected token \"name\" of value \"m\" (\"name\" expected with value \"as\") in \"index\" at line 1 column 15.",
        ),
        (
            "{% from 'm' a %}",
            "Unexpected token \"name\" of value \"a\" (\"name\" expected with value \"import\") in \"index\" at line 1 column 13.",
        ),
        (
            "{% from 'm' import 1 %}",
            "Unexpected token \"number\" of value \"1\" (\"name\" expected) in \"index\" at line 1 column 20.",
        ),
    ]);
}

#[test]
fn extends_inside_a_child_template() {
    let m = module(&env(), "{% extends 'a' %}");
    assert_eq!(
        child(&m, "parent").attr("value"),
        Some(&Attr::Str("a".into()))
    );
    // the parser keeps the first parent; the correctness visitor rejects the second extends
    let e = parse_error(&env(), "{% extends 'a' %}{% extends 'b' %}");
    assert_eq!(
        e.message(),
        "Multiple extends tags are forbidden in \"index\" at line 1."
    );
}

#[test]
fn unknown_and_unexpected_tags() {
    assert_errors(&[
        (
            "{% endif %}",
            "Unknown \"endif\" tag in \"index\" at line 1.",
        ),
        (
            "{% foobar %}",
            "Unknown \"foobar\" tag in \"index\" at line 1.",
        ),
        (
            "{% 1 %}",
            "A block must start with a tag name in \"index\" at line 1.",
        ),
    ]);
}
