//! Compile-time checks done while parsing: `matches` patterns and the correctness visitor.

use super::helpers::*;
use crate::ast::Attr;
use crate::env::Environment;

fn env() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &["upper"], &["max"], &["null", "odd"]);
    env
}

#[test]
fn matches_validates_constant_patterns() {
    let env = env();
    let rows = [
        (
            "'abc'",
            "Regexp \"abc\" passed to \"matches\" is not valid: Delimiter must not be alphanumeric, backslash, or NUL byte",
        ),
        (
            "''",
            "Regexp \"\" passed to \"matches\" is not valid: Empty regular expression",
        ),
        (
            "'/abc'",
            "Regexp \"/abc\" passed to \"matches\" is not valid: No ending delimiter '/' found",
        ),
        (
            "'(abc'",
            "Regexp \"(abc\" passed to \"matches\" is not valid: No ending matching delimiter ')' found",
        ),
        (
            "'/abc/q'",
            "Regexp \"/abc/q\" passed to \"matches\" is not valid: Unknown modifier 'q'",
        ),
        (
            "'\\\\abc'",
            "Regexp \"\\abc\" passed to \"matches\" is not valid: Delimiter must not be alphanumeric, backslash, or NUL byte",
        ),
    ];
    for (pattern, expected) in rows {
        let e = parse_error(&env, &format!("{{{{ a matches {pattern} }}}}"));
        assert_eq!(
            e.message(),
            format!("{expected} in \"index\" at line 1."),
            "{pattern}"
        );
    }
    for pattern in [
        "'/a\\\\/b/i'",
        "'#a#'",
        "'(a(b))'",
        "'{a}'",
        "'<a>'",
        "'[a]u'",
        "' /a/'",
        "'/a/ s'",
    ] {
        assert!(
            parse_named(&env, &format!("{{{{ a matches {pattern} }}}}"), "index").is_ok(),
            "{pattern}"
        );
    }
    // a non-constant pattern is only checked at runtime
    assert!(parse_named(&env, "{{ a matches b }}", "index").is_ok());
}

#[test]
fn correctness_visitor_rejects_content_outside_blocks() {
    let env = env();
    let rows = [
        (
            "{% extends 'a' %}hello",
            "A template that extends another one cannot include content outside Twig blocks. Did you forget to put the content inside a {% block %} tag in \"index\" at line 1?",
        ),
        (
            "{% extends 'a' %}{{ x }}",
            "A template that extends another one cannot include content outside Twig blocks. Did you forget to put the content inside a {% block %} tag in \"index\" at line 1?",
        ),
        (
            "{% block a %}{% extends 'b' %}{% endblock %}",
            "Cannot use \"extend\" in a block in \"index\" at line 1.",
        ),
        (
            "{% macro m() %}{% extends 'b' %}{% endmacro %}",
            "Cannot use \"extend\" in a macro in \"index\" at line 1.",
        ),
        (
            "{% extends 'a' %}{% if x %}{% block b %}{% endblock %}{% endif %}",
            "A \"block\" tag cannot be under a \"if\" tag (line 1) in \"index\" at line 1.",
        ),
    ];
    for (template, expected) in rows {
        assert_eq!(
            parse_error(&env, template).message(),
            expected,
            "{template}"
        );
    }
}

#[test]
fn correctness_visitor_accepts_blank_content_and_non_output_tags() {
    let env = env();
    for template in [
        "{% extends 'a' %}\n  {% set x = 1 %}\n{% block b %}{% endblock %}  ",
        "{% extends 'a' %}{% set x %}{% block b %}{% endblock %}{% endset %}",
        "{% extends 'a' %}{% import 'm' as m %}{% use 'u' %}",
        "{% extends 'a' %}{% macro m() %}{% if x %}{% block b %}{% endblock %}{% endif %}{% endmacro %}",
    ] {
        assert!(parse_named(&env, template, "index").is_ok(), "{template}");
    }
}

#[test]
fn config_tags_outside_the_root_are_deprecated() {
    let env = env();
    let found = deprecations(&env, "{% if x %}{% use 'a' %}{% endif %}");
    assert_eq!(
        found,
        vec!["Since twig/twig 3.28: Using the \"use\" tag outside the root of a template is deprecated in index at line 1.".to_owned()]
    );
    assert!(deprecations(&env, "{% use 'a' %}").is_empty());
}

#[test]
fn parser_callable_functions_remember_their_name() {
    let env = Environment::new();
    let m = module(&env, "{{ block('a') }}{% block a %}{% endblock %}");
    let node = child(child(body0(&m), "0"), "expr");
    assert_eq!(
        node.attr("sandboxed_function_name"),
        Some(&Attr::Str("block".into()))
    );
    assert!(matches!(
        node.attr("sandboxed_function"),
        Some(Attr::Function(_))
    ));
}
