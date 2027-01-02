//! The expression-parser registry, operator builders and the tag trait defaults.

use super::helpers::*;
use crate::ast::{Node, NodeKind as K};
use crate::env::{Environment, Extension};
use crate::error::Error;
use crate::parser::operators::binary::BinaryOperatorParser;
use crate::parser::operators::unary::UnaryOperatorParser;
use crate::parser::operators::{
    Associativity, ExpressionParser, ExpressionParsers, InfixParser, PrecedenceChange, PrefixParser,
};
use crate::parser::tags::TokenParser;
use crate::parser::{Parser, tags};
use crate::token::Token;

#[test]
fn core_operators_expose_their_metadata() {
    let env = Environment::new();
    let mut undescribed = Vec::new();
    for p in env.expression_parsers().iter() {
        let (name, description, precedence) = match p {
            ExpressionParser::Prefix(p) => (
                p.name().to_owned(),
                p.description().to_owned(),
                p.precedence(),
            ),
            ExpressionParser::Infix(p) => (
                p.name().to_owned(),
                p.description().to_owned(),
                p.precedence(),
            ),
        };
        if description.is_empty() {
            undescribed.push(name.clone());
        }
        assert!((0..=600).contains(&precedence), "{name}: {precedence}");
        assert!(!p.type_name().is_empty());
        assert!(!p.class_name().is_empty());
    }
    // like in PHP, only some operators carry a description
    for described in ["?:", "??", "//", "**"] {
        assert!(
            !undescribed.iter().any(|n| n == described),
            "{described} should be described"
        );
    }
    assert!(undescribed.len() < 40);
}

#[test]
fn right_associative_operators() {
    let env = Environment::new();
    for token in ["**", "="] {
        let (_, p) = env.expression_parsers().infix(token).unwrap();
        assert_eq!(p.associativity(), Associativity::Right, "{token}");
    }
    let (_, plus) = env.expression_parsers().infix("+").unwrap();
    assert_eq!(plus.associativity(), Associativity::Left);
}

struct Custom;

impl Extension for Custom {
    fn expression_parsers(&self) -> Vec<ExpressionParser> {
        vec![
            ExpressionParser::prefix(
                UnaryOperatorParser::new(K::NegUnary, "~~", 300)
                    .aliases(&["minus"])
                    .description("custom negation")
                    .operand_precedence(10)
                    .precedence_change(PrecedenceChange::new("acme/x", "9.0", 400)),
            ),
            ExpressionParser::infix(
                BinaryOperatorParser::new(K::ConcatBinary, "<>", 40)
                    .aliases(&["glue"])
                    .description("custom concat")
                    .right(),
            ),
        ]
    }
}

#[test]
fn custom_operators_with_aliases_and_builders() {
    let mut env = plain_env();
    env.add_extension(Custom).unwrap();
    let neg = parse_expr(&env, "~~ a");
    assert_eq!(neg.kind(), K::NegUnary);
    assert_eq!(parse_expr(&env, "minus a").kind(), K::NegUnary);
    assert_eq!(parse_expr(&env, "a <> b").kind(), K::ConcatBinary);
    let right = parse_expr(&env, "a glue b glue c");
    assert_eq!(
        child(&right, "right").kind(),
        K::ConcatBinary,
        "right associative"
    );
    let (_, p) = env.expression_parsers().prefix("minus").unwrap();
    assert_eq!(p.description(), "custom negation");
    assert_eq!(p.aliases(), vec!["minus".to_owned()]);
    assert_eq!(p.precedence_change().map(|c| c.new_precedence), Some(400));
    let (_, p) = env.expression_parsers().infix("glue").unwrap();
    assert_eq!(p.description(), "custom concat");
    assert_eq!(p.associativity(), Associativity::Right);
}

struct Bare;

impl PrefixParser for Bare {
    fn name(&self) -> &str {
        "bare"
    }
    fn precedence(&self) -> i32 {
        1
    }
    fn parse(&self, _parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        Ok(crate::ast::expr::constant("bare", token.line()))
    }
}

struct BareInfix;

impl InfixParser for BareInfix {
    fn name(&self) -> &str {
        "bare"
    }
    fn precedence(&self) -> i32 {
        1
    }
    fn parse(&self, _parser: &mut Parser<'_>, left: Node, _token: Token) -> Result<Node, Error> {
        Ok(left)
    }
}

#[test]
fn trait_defaults_and_registry_lookups() {
    assert_eq!(Bare.description(), "");
    assert!(Bare.aliases().is_empty());
    assert!(Bare.precedence_change().is_none());
    assert_eq!(Bare.operator_tokens(), vec!["bare".to_owned()]);
    assert_eq!(BareInfix.description(), "");
    assert_eq!(BareInfix.associativity(), Associativity::Left);
    assert!(BareInfix.precedence_change().is_none());

    let parsers = ExpressionParsers::new(vec![
        ExpressionParser::prefix(Bare),
        ExpressionParser::infix(BareInfix),
    ]);
    assert!(parsers.prefix("bare").is_some());
    assert!(parsers.infix("bare").is_some());
    assert!(parsers.prefix("other").is_none());
    assert!(parsers.literal().is_none());
    assert_eq!(parsers.ids().len(), 2);
    assert!(parsers.get(99).is_none());
    assert_eq!(
        parsers.operator_tokens(),
        vec!["bare".to_owned(), "bare".to_owned()]
    );
    assert!(parsers.precedence_changes().is_empty());
}

#[test]
fn a_missing_literal_parser_is_reported() {
    let mut env = Environment::empty(super::helpers::plain_options());
    env.add_extension(Custom).unwrap();
    let e = parse_error(&env, "{{ a }}");
    assert!(
        e.message().contains("Unexpected") || e.message().contains("literal"),
        "{}",
        e.message()
    );
}

struct Silent;

impl TokenParser for Silent {
    fn tag(&self) -> &str {
        "silent"
    }
    fn parse(&self, parser: &mut Parser<'_>, token: Token) -> Result<Node, Error> {
        parser.expect(crate::token::TokenType::BlockEnd)?;
        Ok(crate::ast::stmt::flush(token.line()))
    }
}

#[test]
fn token_parser_defaults() {
    assert!(!Silent.is_always_allowed_in_sandbox());
    let mut env = Environment::new();
    env.add_token_parser(Silent);
    let m = module(&env, "{% silent %}");
    assert_eq!(body0(&m).kind(), K::FlushNode);
    assert_eq!(body0(&m).tag(), Some("silent"));
    assert!(tags::core_token_parsers().len() >= 18);
}

#[test]
fn undefined_tag_callbacks_are_consulted() {
    let mut env = Environment::new();
    env.register_undefined_token_parser_callback(|name| {
        (name == "dynamic").then(|| std::sync::Arc::new(Silent) as std::sync::Arc<dyn TokenParser>)
    });
    // the callback returns a parser registered for another tag name: it still parses the block
    let m = module(&env, "{% dynamic %}");
    assert_eq!(body0(&m).kind(), K::FlushNode);
}
