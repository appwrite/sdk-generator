//! Unit tests of the lexer: ports of `LexerTest.php` plus additional cases.
//! Behaviour is additionally checked against PHP's lexer by `tests/lexer_golden.rs`.

mod comments;
mod errors;
mod numbers;
mod offsets;
mod operators;
mod strings;
mod whitespace;

use super::{Lexer, LexerOptions, OperatorSet};
use crate::error::Error;
use crate::source::Source;
use crate::token::{Token, TokenStream, TokenType, TokenValue, Values};

pub(super) fn lexer() -> Lexer {
    Lexer::default()
}

pub(super) fn lex(code: &str) -> TokenStream {
    lexer().tokenize(&Source::new(code, "index")).unwrap()
}

pub(super) fn lex_with(options: LexerOptions, code: &str) -> TokenStream {
    Lexer::new(options)
        .tokenize(&Source::new(code, "index"))
        .unwrap()
}

pub(super) fn lex_err(code: &str) -> Error {
    lexer().tokenize(&Source::new(code, "index")).unwrap_err()
}

pub(super) fn repr(code: &str) -> Vec<String> {
    let stream = lex(code);
    let tokens = stream.tokens();
    tokens[..tokens.len() - 1]
        .iter()
        .map(ToString::to_string)
        .collect()
}

pub(super) fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

pub(super) fn expect(stream: &mut TokenStream, ty: TokenType) -> Token {
    stream.expect(ty, Values::Any, None).unwrap()
}

pub(super) fn expect_value(stream: &mut TokenStream, ty: TokenType, value: &str) -> Token {
    stream.expect(ty, Values::One(value), None).unwrap()
}

#[test]
fn name_label_for_tag() {
    let mut s = lex("{% § %}");
    expect(&mut s, TokenType::BlockStart);
    assert_eq!(expect(&mut s, TokenType::Name).str_value(), "§");
}

#[test]
fn name_label_for_function() {
    let mut s = lex("{{ §() }}");
    expect(&mut s, TokenType::VarStart);
    assert_eq!(expect(&mut s, TokenType::Name).str_value(), "§");
}

#[test]
fn brackets_nesting() {
    let s = lex("{{ {\"a\":{\"b\":\"c\"}} }}");
    let count = |v: &str| {
        s.tokens()
            .iter()
            .filter(|t| t.test(TokenType::Punctuation, Values::One(v)))
            .count()
    };
    assert_eq!(count("{"), 2);
    assert_eq!(count("}"), 2);
}

#[test]
fn full_token_stream_of_a_small_template() {
    assert_eq!(
        repr("a {{ b|c(1, 'd') }} e"),
        strings(&[
            "TEXT_TYPE(a )",
            "VAR_START_TYPE()",
            "NAME_TYPE(b)",
            "OPERATOR_TYPE(|)",
            "NAME_TYPE(c)",
            "OPERATOR_TYPE(()",
            "NUMBER_TYPE(1)",
            "PUNCTUATION_TYPE(,)",
            "STRING_TYPE(d)",
            "PUNCTUATION_TYPE())",
            "VAR_END_TYPE()",
            "TEXT_TYPE( e)",
        ])
    );
}

#[test]
fn empty_and_text_only_templates() {
    assert_eq!(repr(""), Vec::<String>::new());
    assert!(lex("").is_eof());
    assert_eq!(
        repr("hello\r\nworld\r!"),
        strings(&["TEXT_TYPE(hello\nworld\n!)"])
    );
}

#[test]
fn lexer_accessors_and_default_operators() {
    let l = lexer();
    assert_eq!(l.options(), &LexerOptions::default());
    assert!(l.operators().tokens().any(|t| t == "starts with"));
    let custom = Lexer::with_operators(LexerOptions::default(), OperatorSet::new(["foo"]));
    let s = custom.tokenize(&Source::new("{{ a foo b }}", "i")).unwrap();
    let ops: Vec<&str> = s
        .tokens()
        .iter()
        .filter(|t| t.test_type(TokenType::Operator))
        .map(Token::str_value)
        .collect();
    assert_eq!(ops, vec!["foo"]); // "+" is not registered in the custom set
}

#[test]
fn stream_carries_source_and_is_reusable() {
    let source = Source::new("{{ a }}", "tpl");
    let l = lexer();
    let a = l.tokenize(&source).unwrap();
    let b = l.tokenize(&source).unwrap();
    assert_eq!(a.to_string(), b.to_string());
    assert_eq!(a.source().name(), "tpl");
}
