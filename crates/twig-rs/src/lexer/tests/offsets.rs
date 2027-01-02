use super::*;

#[test]
fn tokens_carry_their_source_offset() {
    let mut s = lex("Hello {{ name }}!");
    let expected = [
        (TokenType::Text, 0),
        (TokenType::VarStart, 6),
        (TokenType::Name, 9),
        (TokenType::VarEnd, 14),
        (TokenType::Text, 16),
        (TokenType::Eof, 17),
    ];
    for (ty, offset) in expected {
        let token = s.current().clone();
        assert!(token.test_type(ty), "expected {}", ty.to_english());
        assert_eq!(token.offset(), Some(offset));
        if !s.is_eof() {
            s.next().unwrap();
        }
    }
}

#[test]
fn tokens_carry_their_column() {
    let s = lex("ab\n  {{ name }}");
    let cols: Vec<(String, Option<usize>)> = s
        .tokens()
        .iter()
        .map(|t| (t.to_string(), t.column()))
        .collect();
    assert_eq!(cols[1], ("VAR_START_TYPE()".to_owned(), Some(3)));
    assert_eq!(cols[2], ("NAME_TYPE(name)".to_owned(), Some(6)));
    assert_eq!(cols[3], ("VAR_END_TYPE()".to_owned(), Some(11)));
}

#[test]
fn offsets_allow_recovering_the_raw_expression_source() {
    let template = "Hello {{ name|upper ~ '!' }}";
    let mut s = lex(template);
    expect(&mut s, TokenType::Text);
    let start = expect(&mut s, TokenType::VarStart).offset().unwrap();
    while !s.test(TokenType::VarEnd, Values::Any) {
        s.next().unwrap();
    }
    let end = s.current().offset().unwrap();
    assert_eq!(template[start + 2..end].trim(), "name|upper ~ '!'");
}

#[test]
fn offsets_refer_to_the_original_source_when_line_endings_are_normalised() {
    let template = "Hello\r\n{{ name }}";
    let mut s = lex(template);
    expect(&mut s, TokenType::Text);
    let start = expect(&mut s, TokenType::VarStart).offset().unwrap();
    assert_eq!(&template[start..start + 2], "{{");
    let name = expect(&mut s, TokenType::Name).offset().unwrap();
    assert_eq!(&template[name..name + 4], "name");
    let end = expect(&mut s, TokenType::VarEnd).offset().unwrap();
    assert_eq!(template[start + 2..end].trim(), "name");
}

#[test]
fn block_tag_delimiters_point_at_the_markers() {
    let template = "{% set x = 1 %}";
    let mut s = lex(template);
    assert_eq!(expect(&mut s, TokenType::BlockStart).offset(), Some(0));
    while !s.test(TokenType::BlockEnd, Values::Any) {
        s.next().unwrap();
    }
    let end = s.current().offset().unwrap();
    assert_eq!(&template[end..end + 2], "%}");
}

#[test]
fn closing_delimiter_line_matches_the_marker_line() {
    let s = lex("{% from 'forms.twig'\n  %}");
    let end = s
        .tokens()
        .iter()
        .find(|t| t.token_type() == TokenType::BlockEnd)
        .unwrap();
    assert_eq!((end.line(), end.column()), (2, Some(3)));
}

#[test]
fn column_uses_original_source_offsets() {
    // testSyntaxErrorColumnUsesOriginalSourceOffsets (lexer part): "x\r\n{{ 1__2 }}"
    let s = lex("x\r\n{{ 1__2 }}");
    let name = s
        .tokens()
        .iter()
        .find(|t| t.token_type() == TokenType::Name)
        .unwrap();
    assert_eq!((name.line(), name.column()), (2, Some(5)));
}

#[test]
fn syntax_error_reports_the_column() {
    let e = lex_err("{{ 1 + 3) }}\n{{ ok }}");
    assert_eq!(e.template_line(), Some(1));
    assert_eq!(e.template_column(), Some(9));
    assert!(e.to_string().ends_with("at line 1 column 9."));
}

#[test]
fn offsets_and_columns_are_byte_based() {
    let s = lex("é{{ a }}");
    assert_eq!(s.tokens()[1].offset(), Some(2));
    assert_eq!(s.tokens()[1].column(), Some(3));
}

#[test]
fn synthetic_tokens_have_no_offset() {
    assert_eq!(Token::new(TokenType::Name, "foo", 1).offset(), None);
}
