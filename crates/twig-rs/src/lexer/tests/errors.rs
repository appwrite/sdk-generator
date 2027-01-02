use super::*;

#[test]
fn unterminated_variable() {
    let e = lex_err("\n\n{{\n\nbar\n\n\n");
    assert_eq!(
        e.to_string(),
        "Unclosed \"variable\" in \"index\" at line 3."
    );
}

#[test]
fn unterminated_block() {
    let e = lex_err("\n\n{%\n\nbar\n\n\n");
    assert_eq!(e.raw_message(), "Unclosed \"block\".");
    assert!(
        e.to_string()
            .starts_with("Unclosed \"block\" in \"index\" at line 3"),
        "{e}"
    );
    assert_eq!(e.template_line(), Some(3));
    assert_eq!(e.template_column(), None);
}

#[test]
fn unclosed_bracket_in_expression() {
    for (template, bracket) in [
        ("{{ (1 + 3 }}", "("),
        ("{{ obj[\"a\" }}", "["),
        ("{{ ({ a: 1) }}", "{"),
        ("{{ (([1]) + 3 }}", "("),
    ] {
        let e = lex_err(template);
        assert_eq!(
            e.to_string(),
            format!("Unclosed \"{bracket}\" in \"index\" at line 1."),
            "{template}"
        );
    }
}

#[test]
fn unexpected_bracket_in_expression() {
    for (template, bracket, column) in [
        ("{{ 1 + 3) }}", ")", 9),
        ("{{ obj] }}", "]", 7),
        ("{{ { a: 1 }}", "}", 12),
        ("{{ ([1] + 3)) }}", ")", 13),
    ] {
        let e = lex_err(template);
        assert_eq!(
            e.to_string(),
            format!("Unexpected \"{bracket}\" in \"index\" at line 1 column {column}."),
            "{template}"
        );
        assert!(e.is_syntax());
    }
}

#[test]
fn unclosed_bracket_reports_the_line_of_the_opening_bracket() {
    let e = lex_err("a\n{{ (\n\n 1 }}");
    assert_eq!(e.template_line(), Some(2));
    assert_eq!(e.raw_message(), "Unclosed \"(\".");
}

#[test]
fn mismatched_closing_bracket_reports_the_opener() {
    let e = lex_err("{{ [a, (b] }}");
    assert_eq!(e.raw_message(), "Unclosed \"(\".");
    let e = lex_err("{{ \"a #{ b ) }\" }}");
    assert_eq!(e.raw_message(), "Unclosed \"#{\".");
}

#[test]
fn unexpected_character() {
    let e = lex_err("{{ a @ b }}");
    assert_eq!(
        e.to_string(),
        "Unexpected character \"@\" in \"index\" at line 1 column 6."
    );
    let e = lex_err("a\n{{ `x }}");
    assert_eq!((e.template_line(), e.template_column()), (Some(2), Some(4)));
}

#[test]
fn errors_at_the_end_of_the_stream_do_not_panic() {
    // testErrorsAtTheEndOfTheStream
    for template in ["{{ =", "{{ ..", "{{", "{%", "{{-", "{# x", "{{ 'a'"] {
        let _ = lexer().tokenize(&Source::new(template, "index"));
    }
    assert_eq!(repr("{{ =").len(), 2);
}

#[test]
fn whitespace_at_the_end_of_an_open_tag_is_unclosed() {
    assert_eq!(lex_err("{{ a ").raw_message(), "Unclosed \"variable\".");
    assert_eq!(lex_err("{% a\n").raw_message(), "Unclosed \"block\".");
    assert_eq!(
        lex_err("{{ \"a #{ b ").raw_message(),
        "Unclosed \"variable\"."
    );
    // without trailing whitespace the lexer simply ends
    assert!(lexer().tokenize(&Source::new("{{ a", "i")).is_ok());
}

#[test]
fn unclosed_comment_and_verbatim() {
    assert_eq!(
        lex_err("{# unclosed").to_string(),
        "Unclosed comment in \"index\" at line 1."
    );
    assert_eq!(lex_err("a\n{## doc").raw_message(), "Unclosed comment.");
    let e = lex_err("{% verbatim %}x\ny");
    assert_eq!(
        e.raw_message(),
        "Unexpected end of file: Unclosed \"verbatim\" block."
    );
    assert_eq!(e.template_line(), Some(1));
    assert!(lex_err("{% verbatim %}{% endverbatim foo %}").is_syntax());
}

#[test]
fn error_carries_source_name() {
    let source = Source::with_path("{{ ) }}", "tpl.twig", "/tmp/tpl.twig");
    let e = lexer().tokenize(&source).unwrap_err();
    assert_eq!(e.template_name(), Some("tpl.twig"));
    assert_eq!(e.template_path(), Some("/tmp/tpl.twig"));
}
