//! Port of the documentation-comment tests of `tests/ParserTest.php`.

use super::helpers::*;
use crate::ast::{Node, NodeKind, NodeVisitor, VisitContext};
use crate::env::Environment;
use crate::error::Error;
use std::sync::{Arc, Mutex};

fn env_with_functions() -> Environment {
    let mut env = plain_env();
    ensure(&mut env, &[], &["max"], &[]);
    env
}

#[test]
fn documentation_is_attached_to_nodes() {
    let env = env_with_functions();
    let m = module(
        &env,
        "{## Printed expression #}\n{{ answer }}\n{## Conditional tag #}\n{% if enabled %}Enabled{% endif %}\n{## Do tag #}\n{% do max() %}\n{## Text node #}\nText",
    );
    let body = body0(&m);
    assert_eq!(child(body, "0").kind(), NodeKind::PrintNode);
    assert_eq!(child(body, "0").documentation(), Some("Printed expression"));
    assert_eq!(child(child(body, "0"), "expr").documentation(), None);
    assert_eq!(child(body, "2").kind(), NodeKind::IfNode);
    assert_eq!(child(body, "2").documentation(), Some("Conditional tag"));
    assert_eq!(child(body, "3").kind(), NodeKind::DoNode);
    assert_eq!(child(body, "3").documentation(), Some("Do tag"));
    assert_eq!(child(body, "4").kind(), NodeKind::TextNode);
    assert_eq!(child(body, "4").documentation(), None);
}

#[test]
fn empty_comment_is_not_lexed_as_documentation() {
    let env = plain_env();
    let m = module(
        &env,
        "{##}{{ answer }}\n{% block a %}x{##}{% endblock %}{% block b %}y{% endblock %}",
    );
    let body = body0(&m);
    assert_eq!(child(body, "0").kind(), NodeKind::PrintNode);
    assert_eq!(child(body, "0").documentation(), None);
}

#[test]
fn inline_documentation_before_a_tag_name_is_ignored() {
    let m = module(
        &env_with_functions(),
        "{% ## Not tag documentation\ndo max() %}",
    );
    assert_eq!(body0(&m).documentation(), None);
}

struct DocumentationReader(Arc<Mutex<Vec<(NodeKind, String)>>>);

impl NodeVisitor for DocumentationReader {
    fn enter_node(&mut self, node: Node, _ctx: &VisitContext<'_>) -> Result<Node, Error> {
        if matches!(node.kind(), NodeKind::BlockNode | NodeKind::MacroNode)
            && let Some(doc) = node.documentation()
        {
            self.0.lock().unwrap().push((node.kind(), doc.to_owned()));
        }
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _ctx: &VisitContext<'_>) -> Result<Option<Node>, Error> {
        Ok(Some(node))
    }

    fn priority(&self) -> i32 {
        -1024
    }
}

#[test]
fn documentation_is_available_to_node_visitors() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut env = Environment::new();
    let sink = seen.clone();
    env.add_node_visitor(move || Box::new(DocumentationReader(sink.clone())));
    module(
        &env,
        "{## Block documentation #}{% block content %}{% endblock %}{## Macro documentation #}{% macro input() %}{% endmacro %}",
    );
    let mut got = seen.lock().unwrap().clone();
    got.sort_by_key(|(k, _)| k.php_name());
    assert_eq!(
        got,
        vec![
            (NodeKind::BlockNode, "Block documentation".to_owned()),
            (NodeKind::MacroNode, "Macro documentation".to_owned()),
        ]
    );
}

#[test]
#[ignore = "OptimizerNodeVisitor (print -> text folding) is not ported yet"]
fn documentation_is_removed_from_unsupported_optimized_nodes() {
    let m = module(
        &plain_env(),
        "{## Text node #}\n{{ 'Hello' }}\n{## Block reference #}\n{{ block('content') }}\n{% block content %}Content{% endblock %}",
    );
    let body = body0(&m);
    assert_eq!(child(body, "0").kind(), NodeKind::TextNode);
    assert_eq!(child(body, "0").documentation(), None);
    assert_eq!(child(body, "2").kind(), NodeKind::BlockReferenceExpression);
    assert_eq!(child(body, "2").documentation(), None);
}

#[test]
fn documentation_is_attached_to_assignment_targets() {
    let code = "{% set ## First name\n    first_name, ## Last name\n    last_name = user.first_name, user.last_name\n%}\n{% for ## Product identifier\n    product_id, ## Product\n    product in products\n%}{% endfor %}";
    let m = module(&unoptimized_env(), code);
    let body = body0(&m);
    let names = child(child(body, "0"), "names");
    assert_eq!(child(names, "0").documentation(), Some("First name"));
    assert_eq!(child(names, "1").documentation(), Some("Last name"));
    let for_node = child(body, "1");
    assert_eq!(for_node.kind(), NodeKind::ForNode);
    assert_eq!(
        child(for_node, "key_target").documentation(),
        Some("Product identifier")
    );
    assert_eq!(
        child(for_node, "value_target").documentation(),
        Some("Product")
    );
}

#[test]
fn documentation_is_attached_to_macro_node() {
    let env = Environment::new();
    let m = module(
        &env,
        "{## Input macro #}\n{% macro input() %}{% endmacro %}",
    );
    assert_eq!(
        child(child(&m, "macros"), "input").documentation(),
        Some("Input macro")
    );

    let code = "{## Input macro #}\n{% macro input(## Name argument\nname, ## Value argument\nvalue) %}{% endmacro %}";
    let m = module(&env, code);
    let declaration = body0(&m);
    let mac = child(child(&m, "macros"), "input");
    let args = child(mac, "arguments");
    assert_eq!(declaration.documentation(), None);
    assert_eq!(mac.documentation(), Some("Input macro"));
    assert_eq!(child(args, "0").documentation(), Some("Name argument"));
    assert_eq!(child(args, "0").line(), 3);
    assert_eq!(child(args, "2").documentation(), Some("Value argument"));
    assert_eq!(child(args, "2").line(), 4);
}

#[test]
fn duplicate_macro_keeps_only_the_last_documentation() {
    let env = Environment::new();
    let code = "{## First #}{% macro input() %}{% endmacro %}{## Second #}{% macro input() %}{% endmacro %}";
    let m = module(&env, code);
    assert_eq!(
        child(child(&m, "macros"), "input").documentation(),
        Some("Second")
    );
    for (_, declaration) in child(&m, "body")
        .children()
        .iter()
        .flat_map(|(_, b)| b.children())
    {
        assert_eq!(declaration.documentation(), None);
    }
    let expected = "Since twig/twig 3.29: Defining the macro \"input\" more than once in \"index\" is deprecated and will throw a SyntaxError in Twig 4.0 (previous definition at line 1, new definition at line 1). The last definition is used in Twig 3.";
    assert!(deprecations(&env, code).contains(&expected.to_owned()));
}

#[test]
fn duplicate_macro_deprecations_refer_to_previous_definition() {
    let code = "{% macro input() %}{% endmacro %}\n{% macro input() %}{% endmacro %}\n{% macro input() %}{% endmacro %}";
    let found = deprecations(&Environment::new(), code);
    for (prev, new) in [(1, 2), (2, 3)] {
        let expected = format!(
            "Since twig/twig 3.29: Defining the macro \"input\" more than once in \"index\" is deprecated and will throw a SyntaxError in Twig 4.0 (previous definition at line {prev}, new definition at line {new}). The last definition is used in Twig 3."
        );
        assert!(found.contains(&expected), "{found:?}");
    }
}

/// Not expressible: PHP `setDocumentationTarget(Node)` redirects docs to an arbitrary
/// child, but the Rust parser only knows block and macro targets (`DocTarget`).
#[test]
#[ignore = "no generic documentation target API in the Rust parser (only block and macro targets)"]
fn custom_token_parser_can_set_documentation_target() {
    // PHP: `{## Target documentation #}{% documentation_target %}` where the tag returns
    // `Nodes(['target' => $target])` after `setDocumentationTarget($target)`; the expected
    // result is `node.documentation() == None` and `target.documentation() == "Target documentation"`.
    unimplemented!(
        "needs a `Parser::set_documentation_target` that addresses a child of the returned node"
    );
}
