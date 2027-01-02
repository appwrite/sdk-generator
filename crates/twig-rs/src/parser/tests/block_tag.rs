//! Port of `tests/TokenParser/BlockTokenParserTest.php` (parser parts).

use super::helpers::*;
use crate::ast::NodeKind;

fn block_doc(code: &str) -> Option<String> {
    let env = plain_env();
    let m = module(&env, code);
    let block = child(child(child(&m, "blocks"), "content"), "0");
    assert_eq!(block.kind(), NodeKind::BlockNode, "{code:?}");
    block.documentation().map(str::to_owned)
}

#[test]
fn documented_blocks() {
    let rows: [(&str, &str, Option<&str>); 7] = [
        (
            "documentation comment before block",
            "{## The main content #}\n{% block content %}Hello{% endblock %}",
            Some("The main content"),
        ),
        (
            "symmetric closing marker",
            "{## The main content ##}\n{% block content %}Hello{% endblock %}",
            Some("The main content"),
        ),
        (
            "multiple documentation comments",
            "{## The main content #}\n{## Displayed on every page #}\n{% block content %}Hello{% endblock %}",
            Some("The main content\nDisplayed on every page"),
        ),
        (
            "empty documentation comment",
            "{## #}\n{% block content %}Hello{% endblock %}",
            None,
        ),
        (
            "zero documentation comment",
            "{## 0 #}\n{% block content %}Hello{% endblock %}",
            Some("0"),
        ),
        (
            "regular comment",
            "{# The main content #}\n{% block content %}Hello{% endblock %}",
            None,
        ),
        (
            "unrelated documentation comment",
            "{## Not block documentation #}\nHello\n{% block content %}Hello{% endblock %}",
            None,
        ),
    ];
    for (name, template, expected) in rows {
        assert_eq!(block_doc(template).as_deref(), expected, "{name}");
    }
}

/// Only the parse-time half of the PHP test: the rendered output is checked by the runtime tests.
#[test]
fn documentation_with_whitespace_control_markers() {
    let rows = [
        "A \n{##- The main content #}\n{% block content %}B{% endblock %}",
        "A \n  {##~ The main content #}\n{% block content %}B{% endblock %}",
        "A{## The main content -##}\n  {% block content %}B{% endblock %}",
        "A{## The main content ~##}  \n{% block content %}B{% endblock %}",
    ];
    for template in rows {
        assert_eq!(
            block_doc(template).as_deref(),
            Some("The main content"),
            "{template:?}"
        );
    }
}

#[test]
fn documentation_is_moved_from_the_block_reference() {
    let m = module(
        &unoptimized_env(),
        "{## The main content #}\n{% block content %}Hello{% endblock %}",
    );
    let reference = body0(&m);
    assert_eq!(reference.kind(), NodeKind::BlockReferenceNode);
    assert_eq!(reference.documentation(), None);
    let block = child(child(child(&m, "blocks"), "content"), "0");
    assert_eq!(block.documentation(), Some("The main content"));
}

#[test]
fn documentation_is_preserved_in_child_templates() {
    let m = module(
        &unoptimized_env(),
        "{% extends 'base' %}\n{## The main content #}\n{% block content %}Hello{% endblock %}",
    );
    let block = child(child(child(&m, "blocks"), "content"), "0");
    assert_eq!(block.documentation(), Some("The main content"));
}

#[test]
fn documentation_does_not_cross_special_constructs() {
    let mut env = unoptimized_env();
    ensure(&mut env, &[], &["max"], &[]);
    let rows = [
        (
            "line tag",
            "{## Not do documentation #}\n{% line 10 %}{% do max() %}",
        ),
        (
            "empty verbatim tag",
            "{## Not do documentation #}\n{% verbatim %}{% endverbatim %}{% do max() %}",
        ),
        (
            "whitespace verbatim tag",
            "{## Not do documentation #}\n{% verbatim %} {% endverbatim %}{% do max() %}",
        ),
    ];
    for (name, template) in rows {
        let m = module(&env, template);
        let body = body0(&m);
        let node = if body.kind() == NodeKind::DoNode {
            body
        } else {
            child(body, "1")
        };
        assert_eq!(node.documentation(), None, "{name}");
    }
}

#[test]
fn shortcut_assignment_named_docs_remains_valid() {
    let m = module(
        &crate::env::Environment::new(),
        "{% block title docs=\"The page title\" %}",
    );
    let block = child(child(child(&m, "blocks"), "title"), "0");
    assert_eq!(block.kind(), NodeKind::BlockNode);
    assert_eq!(block.documentation(), None);
}

#[test]
fn documentation_comment_requires_a_line_break() {
    let e = parse_error(
        &crate::env::Environment::new(),
        "{% block ## Description %}Hello{% endblock %}",
    );
    assert!(e.is_syntax());
}
