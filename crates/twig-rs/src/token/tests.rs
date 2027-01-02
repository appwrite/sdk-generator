//! Port of `TokenStreamTest.php` plus tests of `Token` semantics.

use super::*;
use crate::error::Error;
use crate::source::Source;

fn text(value: i64) -> Token {
    Token::new(TokenType::Text, value, 1)
}

fn sample() -> Vec<Token> {
    let mut tokens: Vec<Token> = (1..=7).map(text).collect();
    tokens.push(Token::new(TokenType::Eof, 0, 1));
    tokens
}

fn empty_source() -> Source {
    Source::new("", "")
}

#[test]
fn next() {
    let mut stream = TokenStream::new(sample(), empty_source());
    let mut repr = Vec::new();
    while !stream.is_eof() {
        repr.push(stream.next().unwrap().value().to_string());
    }
    assert_eq!(repr.join(", "), "1, 2, 3, 4, 5, 6, 7");
}

#[test]
fn end_of_template_next() {
    let mut stream = TokenStream::new(
        vec![Token::new(TokenType::BlockStart, 1, 1)],
        empty_source(),
    );
    let mut result = Ok(());
    while !stream.is_eof() {
        if let Err(e) = stream.next() {
            result = Err(e);
            break;
        }
    }
    let e: Error = result.unwrap_err();
    assert!(e.is_syntax());
    assert!(e.to_string().contains("Unexpected end of template"));
}

#[test]
fn end_of_template_look() {
    let mut stream = TokenStream::new(
        vec![Token::new(TokenType::BlockStart, 1, 1)],
        empty_source(),
    );
    let mut result = Ok(());
    while !stream.is_eof() {
        if let Err(e) = stream.look(1) {
            result = Err(e);
            break;
        }
        stream.next().unwrap();
    }
    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("Unexpected end of template")
    );
}

#[test]
fn next_error_uses_the_line_of_the_last_token_and_keeps_advancing() {
    let src = Source::new("", "tpl");
    let mut stream = TokenStream::new(vec![Token::new(TokenType::Name, "a", 7)], src);
    let e = stream.next().unwrap_err();
    assert_eq!(
        e.to_string(),
        "Unexpected end of template in \"tpl\" at line 7."
    );
    assert_eq!(stream.position(), 1);
    assert_eq!(stream.current().str_value(), "a");
}

#[test]
fn look_and_next_if() {
    let mut stream = TokenStream::new(sample(), empty_source());
    assert_eq!(stream.look(1).unwrap().value().to_string(), "2");
    assert_eq!(stream.look(0).unwrap().value().to_string(), "1");
    assert!(stream.look(8).is_err());
    assert!(
        stream
            .next_if(TokenType::Name, Values::Any)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        stream
            .next_if(TokenType::Text, Values::One("1"))
            .unwrap()
            .unwrap()
            .value()
            .to_string(),
        "1"
    );
    assert!(stream.test(TokenType::Text, Values::One("2")));
    assert!(!stream.test(TokenType::Text, Values::One("3")));
}

#[test]
fn expect_success_and_eof_quirk() {
    let mut stream = TokenStream::new(sample(), empty_source());
    let t = stream
        .expect(TokenType::Text, Values::One("1"), None)
        .unwrap();
    assert_eq!(t.value().to_string(), "1");
    // expecting the EOF token itself fails in PHP too: next() runs past the end
    let mut stream = TokenStream::new(vec![Token::new(TokenType::Eof, "", 1)], empty_source());
    assert!(stream.expect(TokenType::Eof, Values::Any, None).is_err());
}

fn name_stream() -> TokenStream {
    let src = Source::new("{% foo %}", "index.twig");
    let tokens = vec![
        Token::new(TokenType::Name, "foo", 3).with_offset(3),
        Token::new(TokenType::Number, 5, 3).with_offset(7),
        Token::new(TokenType::BlockEnd, "", 3).with_offset(8),
        Token::new(TokenType::Eof, "", 3),
    ];
    TokenStream::new(tokens, src)
}

#[test]
fn expect_error_messages() {
    let mut s = name_stream();
    let e = s
        .expect(TokenType::String, Values::One("w"), None)
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "Unexpected token \"name\" of value \"foo\" (\"string\" expected with value \"w\") in \"index.twig\" at line 3 column 4."
    );
    s.expect(TokenType::Name, Values::Any, Some("unused"))
        .unwrap();
    let e = s
        .expect(TokenType::BlockEnd, Values::Any, None)
        .unwrap_err();
    assert_eq!(
        e.to_string(),
        "Unexpected token \"number\" of value \"5\" (\"end of statement block\" expected) in \"index.twig\" at line 3 column 8."
    );
    let e = s
        .expect(TokenType::Name, Values::One("as"), Some("Custom message"))
        .unwrap_err();
    assert!(
        e.raw_message()
            .starts_with("Custom message. Unexpected token \"number\"")
    );
    assert_eq!(e.template_column(), Some(8));
}

#[test]
fn expect_error_omits_falsy_values() {
    // value "" and "0" are falsy in PHP: no ` of value` part
    let src = Source::new("", "t");
    let mut s = TokenStream::new(
        vec![
            Token::new(TokenType::Text, "0", 1),
            Token::new(TokenType::Eof, "", 1),
        ],
        src,
    );
    let e = s
        .expect(TokenType::Name, Values::One("0"), None)
        .unwrap_err();
    assert_eq!(
        e.raw_message(),
        "Unexpected token \"text\" (\"name\" expected)."
    );
    let e = s
        .expect(TokenType::Name, Values::OneOf(&["a", "b"]), None)
        .unwrap_err();
    assert!(
        e.raw_message()
            .ends_with("(\"name\" expected with value \"Array\").")
    );
}

#[test]
fn inject_tokens_and_display() {
    let mut stream = TokenStream::new(
        vec![
            Token::new(TokenType::Name, "a", 1),
            Token::new(TokenType::Name, "c", 1),
            Token::new(TokenType::Eof, "", 1),
        ],
        empty_source(),
    );
    stream.next().unwrap();
    stream.inject_tokens(vec![Token::new(TokenType::Name, "b", 1)]);
    assert_eq!(
        stream.to_string(),
        "NAME_TYPE(a)\nNAME_TYPE(b)\nNAME_TYPE(c)\nEOF_TYPE()"
    );
    assert_eq!(stream.current().str_value(), "b");
    assert_eq!(stream.tokens().len(), 4);
}

#[test]
fn empty_stream_gets_an_eof_token() {
    let stream = TokenStream::new(Vec::new(), empty_source());
    assert!(stream.is_eof());
    assert_eq!(stream.source().name(), "");
}

#[test]
fn deprecations_are_attached() {
    let d = crate::deprecation::Deprecation::twig("3.12", "x");
    let stream = TokenStream::new(Vec::new(), empty_source()).with_deprecations(vec![d.clone()]);
    assert_eq!(stream.deprecations(), [d]);
}

#[test]
fn token_test_semantics() {
    let name = Token::new(TokenType::Name, "foo", 1);
    assert!(name.test_type(TokenType::Name));
    assert!(name.test_name("foo"));
    assert!(!name.test_name("bar"));
    assert!(name.test(TokenType::Name, Values::OneOf(&["x", "foo"])));
    assert!(!name.test(TokenType::Name, Values::OneOf(&[])));
    assert!(!name.test(TokenType::String, Values::Any));
    // a number is compared loosely against a single string, strictly against arrays
    let one = Token::new(TokenType::Number, 1, 1);
    assert!(one.test(TokenType::Number, Values::One("1")));
    assert!(one.test(TokenType::Number, Values::One("1.0")));
    assert!(!one.test(TokenType::Number, Values::One("2")));
    assert!(!one.test(TokenType::Number, Values::OneOf(&["1"])));
    assert!(Token::new(TokenType::Number, 1.5, 1).test(TokenType::Number, Values::One("1.50")));
    // numeric strings compare numerically
    assert!(Token::new(TokenType::Text, "1.0", 1).test(TokenType::Text, Values::One("1")));
    assert!(!Token::new(TokenType::Text, "inf", 1).test(TokenType::Text, Values::One("INF")));
}

#[test]
fn legacy_punctuation_tokens_test_as_operators() {
    // Twig 3.21 turned "(" "[" "|" "." "?" "?:" into operators; old punctuation tests still match
    let paren = Token::new(TokenType::Punctuation, "(", 1);
    assert!(paren.test(TokenType::Operator, Values::Any));
    assert!(paren.test(TokenType::Operator, Values::One("(")));
    assert!(paren.test(TokenType::Operator, Values::OneOf(&["x", "("])));
    assert!(!paren.test(TokenType::Operator, Values::One("+")));
    assert!(
        !Token::new(TokenType::Punctuation, ")", 1).test(TokenType::Operator, Values::One(")"))
    );
    assert!(Token::new(TokenType::Punctuation, ")", 1).test(TokenType::Operator, Values::Any));
    assert!(!Token::new(TokenType::Operator, "(", 1).test(TokenType::Punctuation, Values::Any));
}

#[test]
fn deprecated_arrow_and_spread_types() {
    assert!(Token::new(TokenType::Operator, "=>", 1).test(TokenType::Arrow, Values::Any));
    assert!(!Token::new(TokenType::Operator, "+", 1).test(TokenType::Arrow, Values::Any));
    assert!(Token::new(TokenType::Operator, "...", 1).test(TokenType::Spread, Values::Any));
    assert!(!Token::new(TokenType::Name, "...", 1).test(TokenType::Spread, Values::Any));
}

#[test]
fn token_accessors_and_display() {
    let t = Token::new(TokenType::String, "x", 4)
        .with_offset(10)
        .with_column(Some(3))
        .with_documentation(Some("doc".into()));
    assert_eq!(
        (t.line(), t.offset(), t.column(), t.documentation()),
        (4, Some(10), Some(3), Some("doc"))
    );
    assert_eq!(t.to_string(), "STRING_TYPE(x)");
    assert_eq!(t.to_english(), "string");
    assert_eq!(Token::new(TokenType::Number, 3, 1).str_value(), "");
    assert_eq!(
        Token::new(TokenType::Number, 2.5, 1).to_string(),
        "NUMBER_TYPE(2.5)"
    );
}

#[test]
fn token_type_names() {
    assert_eq!(TokenType::Eof.as_int(), -1);
    assert_eq!(TokenType::Spread.as_int(), 13);
    assert_eq!(TokenType::Name.short_name(), "NAME_TYPE");
    assert_eq!(TokenType::Name.full_name(), "Twig\\Token::NAME_TYPE");
    for n in -1..=13 {
        let ty = TokenType::from_int(n).unwrap();
        assert_eq!(i64::from(ty.as_int()), n);
        assert!(!ty.to_english().is_empty());
        assert!(ty.short_name().ends_with("_TYPE"));
    }
    assert_eq!(TokenType::from_int(14), None);
    assert_eq!(
        TokenType::BlockStart.to_english(),
        "begin of statement block"
    );
    assert_eq!(TokenType::VarEnd.to_english(), "end of print statement");
    assert_eq!(
        TokenType::InterpolationStart.to_english(),
        "begin of string interpolation"
    );
    assert_eq!(TokenType::Eof.to_english(), "end of template");
    assert_eq!(TokenType::Arrow.to_english(), "arrow function");
}

#[test]
fn token_value_semantics() {
    assert!(TokenValue::from("a").is_truthy());
    assert!(!TokenValue::from("").is_truthy());
    assert!(!TokenValue::from("0").is_truthy());
    assert!(!TokenValue::from(0).is_truthy());
    assert!(!TokenValue::from(0.0).is_truthy());
    assert!(TokenValue::from(2.5).is_truthy());
    assert_eq!(TokenValue::from(String::from("x")).as_str(), Some("x"));
    assert_eq!(TokenValue::from(1).as_str(), None);
    assert_eq!(TokenValue::from(7).to_php_string(), "7");
    assert_eq!(TokenValue::from(1e25).to_string(), "1.0E+25");
    assert!(Values::default() == Values::Any);
    assert_eq!(Values::from("a"), Values::One("a"));
    let list: &[&str] = &["a"];
    assert_eq!(Values::from(list), Values::OneOf(list));
}
