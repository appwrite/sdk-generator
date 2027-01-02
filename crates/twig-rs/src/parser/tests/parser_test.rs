//! Port of `tests/ParserTest.php`: tags, macros, deprecations, child bodies.

use super::helpers::*;
use crate::ast::{Attr, Node, NodeKind, expr, stmt};
use crate::env::Environment;
use crate::error::Error;
use crate::parser::Parser;
use crate::parser::tags::TokenParser;
use crate::source::Source;
use crate::token::{Token, TokenStream, TokenType};

fn tok(token_type: TokenType, value: &str) -> Token {
    Token::new(token_type, value, 1)
}

fn stream(tokens: &[(TokenType, &str)]) -> TokenStream {
    let tokens = tokens.iter().map(|(t, v)| tok(*t, v)).collect();
    TokenStream::new(tokens, Source::new("", ""))
}

fn parse_stream_error(code: &str) -> Error {
    let env = Environment::new();
    let s = stream(&[
        (TokenType::BlockStart, ""),
        (TokenType::Name, code),
        (TokenType::BlockEnd, ""),
        (TokenType::Eof, ""),
    ]);
    match Parser::new(&env, s).parse_module() {
        Ok(_) => panic!("expected an error"),
        Err(e) => e,
    }
}

#[test]
fn unknown_tag() {
    let e = parse_stream_error("foo");
    assert!(e.is_syntax());
    assert_eq!(
        e.message(),
        "Unknown \"foo\" tag. Did you mean \"for\" at line 1?"
    );
}

#[test]
fn unknown_tag_without_suggestions() {
    let e = parse_stream_error("foobar");
    assert_eq!(e.message(), "Unknown \"foobar\" tag at line 1.");
    assert_eq!(e.template_line(), Some(1));
}

struct NestedParseTag;

impl TokenParser for NestedParseTag {
    fn tag(&self) -> &str {
        "test"
    }

    fn parse(&self, parser: &mut Parser<'_>, _token: Token) -> Result<Node, Error> {
        // parse another template in the middle of the parsing of the current one
        let nested = stream(&[
            (TokenType::BlockStart, ""),
            (TokenType::Name, "extends"),
            (TokenType::String, "base"),
            (TokenType::BlockEnd, ""),
            (TokenType::Eof, ""),
        ]);
        let outer = std::mem::replace(parser.stream_mut(), nested);
        let result = parser.parse(None, false);
        *parser.stream_mut() = outer;
        result?;
        parser.expect(TokenType::BlockEnd)?;
        Ok(expr::empty_node(1))
    }
}

#[test]
fn parse_is_reentrant() {
    let mut env = unoptimized_env();
    env.add_token_parser(NestedParseTag);
    let s = stream(&[
        (TokenType::BlockStart, ""),
        (TokenType::Name, "test"),
        (TokenType::BlockEnd, ""),
        (TokenType::VarStart, ""),
        (TokenType::Name, "foo"),
        (TokenType::VarEnd, ""),
        (TokenType::Eof, ""),
    ]);
    let mut parser = Parser::new(&env, s);
    let module = parser.parse_module().unwrap();
    assert!(parser.state.parent.is_none());
    assert!(module.node("parent").is_none());
}

#[test]
fn get_var_name_does_not_depend_on_loaders() {
    let env = unoptimized_env();
    let code = "{% from _self import foo %}\n\n{% macro foo() %}\n    {{ foo }}\n{% endmacro %}";
    assert!(parse_named(&env, code, "index").is_ok());
}

fn macro_targets(prefix: &str) -> Vec<(String, Option<&'static str>)> {
    let mut rows = Vec::new();
    for t in ["_self", "macros"] {
        rows.push((format!("{t}.foo{prefix}"), Some("foo")));
        rows.push((format!("({t}.foo{prefix})"), Some("foo")));
        rows.push((format!("{t}.(name){prefix}"), None));
        rows.push((format!("({t}.(name){prefix})"), None));
    }
    rows
}

fn count_macro_refs(env: &Environment, expression: &str, expected: usize) {
    let code = format!("{{% import _self as macros %}}{{{{ {expression} }}}}");
    let m = module(env, &code);
    let (mut refs, mut attrs) = (Vec::new(), Vec::new());
    collect(&m, NodeKind::MacroReferenceExpression, &mut refs);
    collect(&m, NodeKind::GetAttrExpression, &mut attrs);
    assert_eq!(refs.len(), expected, "macro references of {expression:?}");
    assert!(attrs.is_empty(), "attribute expressions of {expression:?}");
}

#[test]
fn macro_targets_only_compile_as_macro_references() {
    let env = Environment::new();
    for t in ["_self", "macros"] {
        for e in [
            format!("{t}.foo()"),
            format!("({t}.foo())"),
            format!("{t}.(name)()"),
            format!("({t}.(name)())"),
        ] {
            count_macro_refs(&env, &e, 1);
        }
    }
}

fn omitted(macro_name: Option<&str>, line: usize) -> String {
    let what = match macro_name {
        Some(n) => format!("the macro \"{n}\""),
        None => "a macro".to_owned(),
    };
    format!(
        "Since twig/twig 3.29: Omitting parentheses when calling {what} is deprecated and will throw a SyntaxError in Twig 4.0; add parentheses after the macro name in \"index\" at line {line}."
    )
}

#[test]
fn macro_targets_without_parentheses_are_deprecated() {
    let env = Environment::new();
    for (expression, name) in macro_targets("") {
        let code = format!("{{% import _self as macros %}}{{{{ {expression} }}}}");
        let found = deprecations(&env, &code);
        assert!(found.contains(&omitted(name, 1)), "{expression}: {found:?}");
        count_macro_refs(&env, &expression, 1);
    }
}

#[test]
fn a_macro_call_without_parentheses_is_reported_once_per_call_site() {
    let env = Environment::new();
    for e in [
        "macros.foo ?? \"x\"",
        "macros.foo ?: \"x\"",
        "name|default(macros.foo)",
    ] {
        let found = deprecations(
            &env,
            &format!("{{% import _self as macros %}}{{{{ {e} }}}}"),
        );
        assert_eq!(found, vec![omitted(Some("foo"), 1)], "{e}");
    }
}

#[test]
fn each_macro_call_without_parentheses_is_reported_on_its_own_line() {
    let code = "{% import _self as macros %}{{ macros.foo ?: 'x' }}\n{{ macros.foo ?: 'x' }}";
    let found = deprecations(&Environment::new(), code);
    assert_eq!(
        found,
        vec![omitted(Some("foo"), 1), omitted(Some("foo"), 2)]
    );
}

#[test]
fn distinct_macro_calls_on_the_same_line_are_both_reported() {
    let code = "{% import _self as macros %}{{ macros.foo }}{{ macros.bar }}";
    let found = deprecations(&Environment::new(), code);
    assert_eq!(
        found,
        vec![omitted(Some("foo"), 1), omitted(Some("bar"), 1)]
    );
}

#[test]
fn a_dynamic_macro_call_without_parentheses_is_reported_without_a_name() {
    let code = "{% import _self as macros %}{{ macros.(name) ?: \"x\" }}";
    assert_eq!(
        deprecations(&Environment::new(), code),
        vec![omitted(None, 1)]
    );
}

#[test]
fn a_macro_call_with_parentheses_does_not_silence_one_without_on_the_same_line() {
    let code = "{% import _self as macros %}{{ macros.foo() }}{{ macros.foo }}";
    assert_eq!(
        deprecations(&Environment::new(), code),
        vec![omitted(Some("foo"), 1)]
    );
}

#[test]
fn macro_targets_without_parentheses_are_allowed_in_defined_test() {
    let env = Environment::new();
    for (expression, _) in macro_targets("") {
        let code = format!(
            "{{% import _self as macros %}}{{{{ {expression} is defined }}}}{{{{ {expression} is not defined }}}}"
        );
        let m = module(&env, &code);
        let (mut refs, mut attrs) = (Vec::new(), Vec::new());
        collect(&m, NodeKind::MacroReferenceExpression, &mut refs);
        collect(&m, NodeKind::GetAttrExpression, &mut attrs);
        assert_eq!(refs.len(), 2, "{expression}");
        assert!(attrs.is_empty(), "{expression}");
        let found = deprecations(&env, &code);
        assert!(
            found.iter().all(|d| !d.contains("Omitting parentheses")),
            "{expression}: {found:?}"
        );
    }
}

#[test]
fn macro_targets_with_parentheses_are_deprecated_in_defined_test() {
    let env = Environment::new();
    let expected = "Since twig/twig 3.29: Using parentheses when testing a macro with the \"defined\" test is deprecated and will throw a SyntaxError in Twig 4.0; remove the parentheses after the macro name in \"index\" at line 1.";
    for t in ["_self", "macros"] {
        for e in [
            format!("{t}.foo()"),
            format!("({t}.foo())"),
            format!("{t}.(name)()"),
            format!("({t}.(name)())"),
        ] {
            let code = format!("{{% import _self as macros %}}{{{{ {e} is defined }}}}");
            assert!(
                deprecations(&env, &code).contains(&expected.to_owned()),
                "{e}"
            );
            count_macro_refs(&env, &format!("{e} is defined"), 1);
        }
    }
}

#[test]
fn implicit_macro_argument_default_values() {
    let env = Environment::new();
    let m = module(&env, "{% macro marco (po, lo = true) %}{% endmacro %}");
    let args = child(child(child(&m, "macros"), "marco"), "arguments");
    assert!(child(args, "1").has_attr("is_implicit"));
    assert_eq!(child(args, "1").attr("value"), Some(&Attr::Null));
    assert!(!child(args, "3").has_attr("is_implicit"));
    assert_eq!(child(args, "3").attr("value"), Some(&Attr::Bool(true)));
}

#[test]
fn macro_declaration_is_represented_in_the_template_body() {
    let env = Environment::new();
    let m = module(&env, "{% macro input() %}{% endmacro %}");
    let declaration = body0(&m);
    assert_eq!(declaration.kind(), NodeKind::MacroDeclarationNode);
    assert_eq!(declaration.name_attr(), Some("input"));
    assert_eq!(declaration.tag(), Some("macro"));
    assert_eq!(child(&m, "macros").len(), 1);
    assert_ne!(declaration, child(child(&m, "macros"), "input"));
}

#[test]
fn embedded_templates_have_sequential_indices() {
    let env = Environment::new();
    let m = module(
        &env,
        "{% embed \"first\" %}{% endembed %}{% embed \"second\" %}{% endembed %}",
    );
    let embeds = m
        .attr("embedded_templates")
        .and_then(Attr::as_node)
        .unwrap();
    assert_eq!(child(embeds, "0").attr("index"), Some(&Attr::Int(1)));
    assert_eq!(child(embeds, "1").attr("index"), Some(&Attr::Int(2)));
}

const CHILD: &str = "{% extends \"base\" %}\n\n{% block header %}\n    header\n{% endblock %}\n\n{% set foo = 'bar' %}\n\n{% block footer %}\n    footer\n{% endblock %}\n";
const PARENT: &str = "{% block header %}\n    header\n{% endblock %}\n\n{% set foo = 'bar' %}\n\n{% block footer %}\n    footer\n{% endblock %}\n";

#[test]
fn body_for_child_templates() {
    let m = module(&Environment::new(), CHILD);
    let body = body0(&m);
    assert_eq!(body.len(), 2);
    assert_eq!(child(body, "0").tag(), Some("extends"));
    assert_eq!(child(body, "4").tag(), Some("set"));
}

#[test]
fn body_for_parent_templates() {
    let m = module(&Environment::new(), PARENT);
    let body = body0(&m);
    assert_eq!(body.len(), 5);
    assert_eq!(child(body, "0").tag(), Some("block"));
    assert_eq!(child(body, "1").kind(), NodeKind::TextNode);
    assert_eq!(child(body, "2").tag(), Some("set"));
    assert_eq!(child(body, "3").kind(), NodeKind::TextNode);
    assert_eq!(child(body, "4").tag(), Some("block"));
}

struct SetParentTag(&'static str, bool);

impl TokenParser for SetParentTag {
    fn tag(&self) -> &str {
        self.0
    }

    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        parser.state.parent = Some(expr::constant("base", token.line()));
        parser.expect(TokenType::BlockEnd)?;
        Ok(if self.1 {
            stmt::text("   ", token.line())
        } else {
            stmt::block_reference("missing", token.line())
        })
    }
}

#[test]
fn cleanup_body_for_child_templates_with_a_single_node_body() {
    let mut env = Environment::new();
    env.add_token_parser(SetParentTag("set_parent", true));
    let m = module(&env, "{% set_parent %}");
    assert_eq!(body0(&m).kind(), NodeKind::EmptyNode);
}

#[test]
fn cleanup_body_accepts_an_unregistered_block_reference() {
    let mut env = Environment::new();
    env.add_token_parser(SetParentTag("unregistered_block_reference", false));
    let m = module(&env, "{% unregistered_block_reference %}");
    assert_eq!(body0(&m).kind(), NodeKind::EmptyNode);
}
