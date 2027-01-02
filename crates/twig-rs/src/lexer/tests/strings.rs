use super::*;

fn string_value(code: &str) -> String {
    let mut s = lex(code);
    expect(&mut s, TokenType::VarStart);
    expect(&mut s, TokenType::String).str_value().to_owned()
}

fn deprecations(code: &str) -> Vec<String> {
    lex(code)
        .deprecations()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn string_with_escaped_delimiter() {
    assert_eq!(string_value(r"{{ '\x6' }}"), "\x06");
    assert_eq!(string_value(r"{{ '\065\x64' }}"), "5d");
    // octal escape overflowing a single byte is constrained with % 256: "\xff" (lossy, invalid UTF-8)
    assert_eq!(string_value(r"{{ '\777' }}"), "\u{fffd}");
    // octal escape exactly equal to 256 wraps around to a NUL byte
    assert_eq!(string_value(r"{{ '\400' }}"), "\0");
    assert_eq!(string_value(r"{{ 'App\\Test' }}"), r"App\Test");
    assert_eq!(string_value(r#"{{ "App\#{var}" }}"#), "App#{var}");
    assert_eq!(string_value(r"{{ 'foo \' bar' }}"), "foo ' bar");
    assert_eq!(string_value(r#"{{ "foo \" bar" }}"#), "foo \" bar");
    assert_eq!(string_value(r"{{ '\f\n\r\t\v' }}"), "\x0c\n\r\t\x0b");
    assert_eq!(string_value(r"{{ '\\f\\n\\r\\t\\v' }}"), r"\f\n\r\t\v");
    assert_eq!(string_value(r"{{ 'Ymd\\THis' }}"), r"Ymd\THis");
}

#[test]
fn escape_edge_cases() {
    assert_eq!(string_value(r"{{ '\x41' }}"), "A");
    assert_eq!(string_value(r"{{ '\xA' }}"), "\n");
    assert_eq!(string_value(r"{{ '\x414' }}"), "A4");
    assert_eq!(string_value(r"{{ '\0' }}"), "\0");
    assert_eq!(string_value(r"{{ '\1234' }}"), "S4");
    assert_eq!(string_value(r"{{ '\08' }}"), "\x008");
    // multi-byte sequences assembled from escapes are valid UTF-8
    assert_eq!(string_value(r"{{ '\xc3\xa9' }}"), "é");
    // a lone trailing backslash cannot occur in a literal; in a string part it is kept
    assert_eq!(string_value("{{ 'a\\\nb' }}"), "a\nb");
}

#[test]
fn unknown_escapes_drop_the_backslash_and_deprecate() {
    assert_eq!(string_value(r"{{ 'App\Test' }}"), "AppTest");
    assert_eq!(string_value(r"{{ '\x' }}"), "x");
    assert_eq!(string_value(r"{{ '\xg' }}"), "xg");
    assert_eq!(string_value(r"{{ '\8\9' }}"), "89");
    assert_eq!(string_value(r"{{ '\#a' }}"), "#a");
    assert_eq!(string_value(r"{{ '\#{' }}"), "#{");
    assert_eq!(string_value(r"{{ '\a\b\e' }}"), "abe");
    assert_eq!(deprecations(r"{{ '\#{' }}"), Vec::<String>::new());
    assert_eq!(deprecations(r"{{ '\x41\n' }}").len(), 0);
}

#[test]
fn deprecation_messages() {
    assert_eq!(
        deprecations(r"{{ 'App\Test' }}"),
        [
            "Since twig/twig 3.12: Character \"T\" should not be escaped; the \"\\\" character is ignored in Twig 3 but will not be in Twig 4. Please remove the extra \"\\\" character at position 5 in \"index\" at line 1."
        ]
    );
    assert_eq!(
        deprecations(r#"{{ "foo \' bar" }}"#),
        [
            "Since twig/twig 3.12: Character \"'\" should not be escaped; the \"\\\" character is ignored in Twig 3 but will not be in Twig 4. Please remove the extra \"\\\" character at position 6 in \"index\" at line 1."
        ]
    );
    assert_eq!(
        deprecations(r#"{{ 'foo \" bar' }}"#),
        [
            "Since twig/twig 3.12: Character \"\"\" should not be escaped; the \"\\\" character is ignored in Twig 3 but will not be in Twig 4. Please remove the extra \"\\\" character at position 6 in \"index\" at line 1."
        ]
    );
    assert_eq!(string_value(r#"{{ "foo \' bar" }}"#), "foo ' bar");
    assert_eq!(string_value(r#"{{ 'foo \" bar' }}"#), "foo \" bar");
    let d = deprecations("a\n{{ 'x\\q' }}");
    assert!(
        d[0].ends_with("at position 3 in \"index\" at line 2."),
        "{d:?}"
    );
    // a multi-byte escaped character is reported whole
    assert!(deprecations("{{ 'a\\é' }}")[0].contains("Character \"é\""));
}

#[test]
fn string_with_interpolation() {
    let mut s = lex("foo {{ \"bar #{ baz + 1 }\" }}");
    expect_value(&mut s, TokenType::Text, "foo ");
    expect(&mut s, TokenType::VarStart);
    expect_value(&mut s, TokenType::String, "bar ");
    expect(&mut s, TokenType::InterpolationStart);
    expect_value(&mut s, TokenType::Name, "baz");
    expect_value(&mut s, TokenType::Operator, "+");
    expect_value(&mut s, TokenType::Number, "1");
    expect(&mut s, TokenType::InterpolationEnd);
    expect(&mut s, TokenType::VarEnd);
}

#[test]
fn string_with_escaped_interpolation() {
    assert_eq!(string_value(r#"{{ "bar \#{baz+1}" }}"#), "bar #{baz+1}");
}

#[test]
fn string_with_hash() {
    assert_eq!(string_value(r#"{{ "bar # baz" }}"#), "bar # baz");
    assert_eq!(string_value(r##"{{ "#" }}"##), "#");
    assert_eq!(string_value(r#"{{ "a##" }}"#), "a##");
    assert_eq!(string_value("{{ 'a#{b}' }}"), "a#{b}");
}

#[test]
fn string_with_unterminated_interpolation() {
    let e = lex_err("{{ \"bar #{x\" }}");
    assert!(e.to_string().starts_with("Unclosed \"\"\""), "{e}");
}

#[test]
fn string_with_nested_interpolations() {
    let mut s = lex("{{ \"bar #{ \"foo#{bar}\" }\" }}");
    expect(&mut s, TokenType::VarStart);
    expect_value(&mut s, TokenType::String, "bar ");
    expect(&mut s, TokenType::InterpolationStart);
    expect_value(&mut s, TokenType::String, "foo");
    expect(&mut s, TokenType::InterpolationStart);
    expect_value(&mut s, TokenType::Name, "bar");
    expect(&mut s, TokenType::InterpolationEnd);
    expect(&mut s, TokenType::InterpolationEnd);
    expect(&mut s, TokenType::VarEnd);
}

#[test]
fn string_with_nested_interpolations_in_block() {
    let mut s = lex("{% foo \"bar #{ \"foo#{bar}\" }\" %}");
    expect(&mut s, TokenType::BlockStart);
    expect_value(&mut s, TokenType::Name, "foo");
    expect_value(&mut s, TokenType::String, "bar ");
    expect(&mut s, TokenType::InterpolationStart);
    expect_value(&mut s, TokenType::String, "foo");
    expect(&mut s, TokenType::InterpolationStart);
    expect_value(&mut s, TokenType::Name, "bar");
    expect(&mut s, TokenType::InterpolationEnd);
    expect(&mut s, TokenType::InterpolationEnd);
    expect(&mut s, TokenType::BlockEnd);
}

#[test]
fn interpolation_containing_braces_and_whitespace() {
    assert_eq!(
        repr("{{ \"a #{ {b: 1} } c\" }}"),
        strings(&[
            "VAR_START_TYPE()",
            "STRING_TYPE(a )",
            "INTERPOLATION_START_TYPE()",
            "PUNCTUATION_TYPE({)",
            "NAME_TYPE(b)",
            "PUNCTUATION_TYPE(:)",
            "NUMBER_TYPE(1)",
            "PUNCTUATION_TYPE(})",
            "INTERPOLATION_END_TYPE()",
            "STRING_TYPE( c)",
            "VAR_END_TYPE()",
        ])
    );
    assert_eq!(repr("{{ \"#{}\" }}")[1], "INTERPOLATION_START_TYPE()");
}

#[test]
fn custom_interpolation_delimiters() {
    let options = LexerOptions {
        interpolation: ("#[".into(), "]".into()),
        ..LexerOptions::default()
    };
    // like in PHP the string part regex only stops at "#{": the custom opener is
    // recognised at the start of a string part only
    let s = lex_with(options.clone(), "{{ \"#[ b ] c\" }}");
    let types: Vec<TokenType> = s.tokens().iter().map(Token::token_type).collect();
    assert!(types.contains(&TokenType::InterpolationStart));
    assert!(types.contains(&TokenType::InterpolationEnd));
    let s = lex_with(options, "{{ \"a #[ b ] c\" }}");
    assert!(
        !s.tokens()
            .iter()
            .any(|t| t.token_type() == TokenType::InterpolationStart)
    );
}

#[test]
fn unicode_strings() {
    for text in [
        "日本では、春になると桜の花が咲きます。多くの人々は、公園や川の近くに集まり、お花見を楽しみます。",
        "في العالم العربي، يُعتبر الخط العربي أحد أجمل أشكال الفن.",
    ] {
        assert_eq!(string_value(&format!("{{{{ \"{text}\" }}}}")), text);
        assert_eq!(string_value(&format!("{{{{ '{text}' }}}}")), text);
    }
}

#[test]
fn newlines_in_strings_are_normalised() {
    assert_eq!(string_value("{{ 'a\r\nb\rc' }}"), "a\nb\nc");
    assert_eq!(string_value("{{ \"a\r\nb#{c}\" }}"), "a\nb");
}

#[test]
fn adjacent_strings_are_separate_tokens() {
    assert_eq!(
        repr("{{ 'a''b' }}"),
        strings(&[
            "VAR_START_TYPE()",
            "STRING_TYPE(a)",
            "STRING_TYPE(b)",
            "VAR_END_TYPE()"
        ])
    );
}

#[test]
fn string_errors() {
    assert_eq!(
        lex_err("{{ 'a").to_string(),
        "Unexpected character \"'\" in \"index\" at line 1 column 4."
    );
    assert_eq!(
        lex_err("{{ \"a").to_string(),
        "Unclosed \"\"\" in \"index\" at line 1."
    );
    // a trailing backslash inside a double quoted string cannot be consumed
    let e = lex_err("{{ \"a\\");
    assert_eq!(e.raw_message(), "Unexpected character \"\\\".");
}
