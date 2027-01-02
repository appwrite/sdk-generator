use super::*;

fn texts(code: &str) -> Vec<String> {
    lex(code)
        .tokens()
        .iter()
        .filter(|t| t.token_type() == TokenType::Text)
        .map(|t| t.str_value().to_owned())
        .collect()
}

#[test]
fn trim_modifier_on_both_sides() {
    assert_eq!(texts("a  {{- b -}}  c"), ["a", "c"]);
    assert_eq!(
        texts("a \n\t {%- if x -%} \n y {%- endif -%} \n z"),
        ["a", "y", "z"]
    );
    assert_eq!(texts("a {#- c -#} b"), ["a", "b"]);
}

#[test]
fn line_trim_modifier_keeps_line_breaks() {
    assert_eq!(texts("a  \n {{~ b ~}} \t\n c"), ["a  \n", "\n c"]);
    assert_eq!(texts("x \t {%~ if a ~%}  \n y"), ["x", "\n y"]);
    assert_eq!(texts("a\n\n  {{~ b }}"), ["a\n\n"]);
}

#[test]
fn trim_modifier_removes_all_following_whitespace() {
    assert_eq!(texts("{{ a -}}\n\n  b"), ["b"]);
    assert_eq!(texts("{% if a -%}\n\n b"), ["b"]);
}

#[test]
fn block_end_swallows_one_line_break() {
    assert_eq!(texts("{% if a %}\nb"), ["b"]);
    assert_eq!(texts("{% if a %}\r\nb"), ["b"]);
    assert_eq!(texts("{% if a %}\rb"), ["b"]);
    assert_eq!(texts("{% if a %}\n\nb"), ["\nb"]);
    // variables do not
    assert_eq!(texts("{{ a }}\nb"), ["\nb"]);
}

#[test]
fn text_trim_character_set() {
    // rtrim() default set contains NUL and VT but not FF; line trim keeps \r and \n
    assert_eq!(texts("a\0\x0b {{- b }}"), ["a"]);
    assert_eq!(texts("a\x0c {{- b }}"), ["a\x0c"]);
    assert_eq!(texts("a\0\x0b {{~ b }}"), ["a"]);
    assert_eq!(texts("a\r {{~ b }}"), ["a\n"]);
}

#[test]
fn verbatim() {
    assert_eq!(
        repr("{% verbatim %}{{ a }}{% endverbatim %}"),
        strings(&["TEXT_TYPE({{ a }})"])
    );
    assert_eq!(
        repr("a{% verbatim %}  b  {% endverbatim %}c"),
        strings(&["TEXT_TYPE(a)", "TEXT_TYPE(  b  )", "TEXT_TYPE(c)"])
    );
    assert_eq!(
        repr("{%verbatim%}x{%endverbatim%}"),
        strings(&["TEXT_TYPE(x)"])
    );
    assert!(repr("{% verbatim %}{% endverbatim %}").is_empty());
    assert_eq!(
        repr("{% verbatim %}a{% endverbatim %}{% verbatim %}b{% endverbatim %}"),
        strings(&["TEXT_TYPE(a)", "TEXT_TYPE(b)"])
    );
    assert_eq!(
        repr("{% verbatim %}\nx\r\ny\n{% endverbatim %}\nz"),
        strings(&["TEXT_TYPE(\nx\ny\n)", "TEXT_TYPE(\nz)"])
    );
}

#[test]
fn verbatim_whitespace_control() {
    assert_eq!(
        repr("{% verbatim -%}  b  {%- endverbatim %}"),
        strings(&["TEXT_TYPE(b)"])
    );
    assert_eq!(
        repr("{% verbatim ~%} \t b \t {%~ endverbatim ~%} \t c"),
        strings(&["TEXT_TYPE(b)", "TEXT_TYPE(c)"])
    );
    assert_eq!(
        repr("{%- verbatim %}x{% endverbatim %}"),
        strings(&["TEXT_TYPE(x)"])
    );
}

#[test]
fn verbatim_that_is_not_verbatim() {
    // "verbatimx" is a regular block tag
    assert_eq!(repr("{% verbatimx %}")[1], "NAME_TYPE(verbatimx)");
    // the ending tag requires the exact name
    assert!(
        lexer()
            .tokenize(&Source::new("{% verbatim %}{% endverbatim foo %}", "i"))
            .is_err()
    );
}

#[test]
fn verbatim_text_token_line_is_taken_after_the_block() {
    // quirk of Lexer::lexRawData(): the token is pushed after the cursor moved
    let s = lex("{% verbatim %}a\nb\n{% endverbatim %}");
    assert_eq!(s.tokens()[0].line(), 3);
    assert_eq!(s.tokens()[0].offset(), Some(14));
}

#[test]
fn line_directive() {
    let mut s = lex("foo\nbar\n{% line 10 %}\n{{\nbaz\n}}\n");
    assert_eq!(expect(&mut s, TokenType::Text).line(), 1);
    assert_eq!(expect(&mut s, TokenType::Text).line(), 10);
    assert_eq!(expect(&mut s, TokenType::VarStart).line(), 11);
    assert_eq!(expect(&mut s, TokenType::Name).line(), 12);
}

#[test]
fn line_directive_inline() {
    let mut s = lex("foo\nbar{% line 10 %}{{\nbaz\n}}\n");
    assert_eq!(expect(&mut s, TokenType::Text).line(), 1);
    assert_eq!(expect(&mut s, TokenType::VarStart).line(), 10);
    assert_eq!(expect(&mut s, TokenType::Name).line(), 11);
}

#[test]
fn line_directive_variants() {
    assert_eq!(lex("{% line  5  %}x").tokens()[0].line(), 5);
    assert!(repr("{% line 1 %}").is_empty());
    // not a directive: lexed as a regular block
    assert_eq!(repr("{% line x %}")[1], "NAME_TYPE(line)");
    assert_eq!(repr("{% lines 3 %}")[1], "NAME_TYPE(lines)");
    assert_eq!(repr("{% line %}")[1], "NAME_TYPE(line)");
    // the number saturates like PHP's (int) cast
    assert_eq!(
        lex("{% line 99999999999999999999 %}{{ a }}").tokens()[0].line(),
        i64::MAX as usize
    );
}

#[test]
fn custom_delimiters() {
    let options = LexerOptions {
        tag_comment: ("[#".into(), "#]".into()),
        tag_block: ("/#".into(), "#/".into()),
        tag_variable: ("{#".into(), "#}".into()),
        ..LexerOptions::default()
    };
    let mut s = lex_with(
        options,
        "[# comment #]{# variable #}/# if true #/true/# endif #/",
    );
    expect(&mut s, TokenType::VarStart);
    expect_value(&mut s, TokenType::Name, "variable");
    expect(&mut s, TokenType::VarEnd);
    expect(&mut s, TokenType::BlockStart);
    expect_value(&mut s, TokenType::Name, "if");
    expect_value(&mut s, TokenType::Name, "true");
    expect(&mut s, TokenType::BlockEnd);
    expect_value(&mut s, TokenType::Text, "true");
    expect(&mut s, TokenType::BlockStart);
    expect_value(&mut s, TokenType::Name, "endif");
    expect(&mut s, TokenType::BlockEnd);
}

#[test]
fn custom_whitespace_markers() {
    let options = LexerOptions {
        whitespace_trim: "@".into(),
        whitespace_line_trim: "&".into(),
        ..LexerOptions::default()
    };
    let s = lex_with(options.clone(), "x  {{@ a @}}  y");
    assert_eq!(
        s.to_string(),
        "TEXT_TYPE(x)\nVAR_START_TYPE()\nNAME_TYPE(a)\nVAR_END_TYPE()\nTEXT_TYPE(y)\nEOF_TYPE()"
    );
    let s = lex_with(options, "x \n {{& a &}} \n y");
    assert_eq!(s.tokens()[0].str_value(), "x \n");
    assert_eq!(
        s.tokens().last().map(|t| t.token_type()),
        Some(TokenType::Eof)
    );
}

#[test]
fn custom_line_trim_characters() {
    let options = LexerOptions {
        whitespace_line_chars: " ".into(),
        ..LexerOptions::default()
    };
    let s = lex_with(options, "{{ a ~}} \t x");
    assert_eq!(s.tokens()[3].str_value(), "\t x");
}

#[test]
fn tag_starts_overlapping_with_strings_are_skipped() {
    // the pre-scan also finds "{{" inside the string; the lexer must skip it
    assert_eq!(repr("{{ \"{{\" }}{{ b }}").len(), 6);
    assert_eq!(
        repr("{{ '{%' }}x"),
        strings(&[
            "VAR_START_TYPE()",
            "STRING_TYPE({%)",
            "VAR_END_TYPE()",
            "TEXT_TYPE(x)"
        ])
    );
}

#[test]
fn crlf_newlines_are_normalised_in_text() {
    assert_eq!(
        repr("a\r\n{{ b }}\r\nc"),
        strings(&[
            "TEXT_TYPE(a\n)",
            "VAR_START_TYPE()",
            "NAME_TYPE(b)",
            "VAR_END_TYPE()",
            "TEXT_TYPE(\nc)"
        ])
    );
    // line counting treats "\r\n" and "\r" as one line break each
    let s = lex("a\r\nb\rc\n{{ x }}");
    let var = s
        .tokens()
        .iter()
        .find(|t| t.token_type() == TokenType::VarStart)
        .unwrap();
    assert_eq!(var.line(), 4);
}
