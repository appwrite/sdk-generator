use super::*;

#[test]
fn comments_are_skipped() {
    assert_eq!(
        repr("a{# c #}b"),
        strings(&["TEXT_TYPE(a)", "TEXT_TYPE(b)"])
    );
    assert_eq!(repr("{# c #}\nb"), strings(&["TEXT_TYPE(b)"]));
    assert_eq!(repr("{# c #}\r\nb"), strings(&["TEXT_TYPE(b)"]));
    assert_eq!(repr("{# c #}\rb"), strings(&["TEXT_TYPE(b)"]));
    assert_eq!(repr("{# c #}\n\nb"), strings(&["TEXT_TYPE(\nb)"]));
    assert_eq!(repr("{# {{ nested }} #}{{ a }}")[0], "VAR_START_TYPE()");
    assert_eq!(repr("{##}"), Vec::<String>::new());
    assert_eq!(repr("{# #} #}"), strings(&["TEXT_TYPE( #})"]));
}

#[test]
fn text_after_comment_with_ignored_tag_starts_is_emitted() {
    assert_eq!(
        repr("{# {{ #} trailing text"),
        strings(&["TEXT_TYPE( trailing text)"])
    );
    assert_eq!(repr("{# {% #} after"), strings(&["TEXT_TYPE( after)"]));
    assert_eq!(repr("{# {# #} after"), strings(&["TEXT_TYPE( after)"]));
}

#[test]
fn text_after_comment_with_ignored_trimmed_tag_start_is_emitted() {
    assert_eq!(
        repr("{# {{- #} trailing text"),
        strings(&["TEXT_TYPE( trailing text)"])
    );
    assert_eq!(repr("{# {{ #}"), Vec::<String>::new());
}

#[test]
fn long_comments_do_not_blow_up() {
    // testLongComments / testLongVerbatim / testLongVar / testLongBlock
    let long = "*".repeat(100_000);
    lex(&format!("{{# {long} #}}"));
    lex(&format!("{{% verbatim %}}{long}{{% endverbatim %}}"));
    let x = "x".repeat(100_000);
    lex(&format!("{{{{ {x} }}}}"));
    lex(&format!("{{% {x} %}}"));
}

#[test]
fn inline_comments_for_variable() {
    for template in [
        "{{\n            \"me\"\n            # this is an inline comment\n        }}",
        "{{\n            # this is an inline comment\n            \"me\"\n        }}",
        "{{\n            \"me\" # this is an inline comment\n        }}",
        "{{\n            # c1\n            \"me\" # c2\n            # c3\n        }}",
    ] {
        let mut s = lex(template);
        expect(&mut s, TokenType::VarStart);
        expect_value(&mut s, TokenType::String, "me");
        expect(&mut s, TokenType::VarEnd);
        assert!(s.is_eof());
    }
}

#[test]
fn inline_comments_for_block() {
    for template in [
        "{%\n if true\n # this is an inline comment\n %}me{% endif %}",
        "{%\n # this is an inline comment\n if true\n %}me{% endif %}",
        "{%\n if true # this is an inline comment\n %}me{% endif %}",
        "{%\n # c1\n if true # c2\n # c3\n %}me{% endif %}",
    ] {
        let mut s = lex(template);
        expect(&mut s, TokenType::BlockStart);
        expect_value(&mut s, TokenType::Name, "if");
        expect_value(&mut s, TokenType::Name, "true");
        expect(&mut s, TokenType::BlockEnd);
        expect_value(&mut s, TokenType::Text, "me");
        expect(&mut s, TokenType::BlockStart);
        expect_value(&mut s, TokenType::Name, "endif");
        expect(&mut s, TokenType::BlockEnd);
        assert!(s.is_eof());
    }
}

#[test]
fn inline_comment_with_hash_in_string_and_in_comment() {
    let mut s = lex("{{ \"me # this is NOT an inline comment\" }}");
    expect(&mut s, TokenType::VarStart);
    expect_value(
        &mut s,
        TokenType::String,
        "me # this is NOT an inline comment",
    );
    expect(&mut s, TokenType::VarEnd);
    assert!(s.is_eof());
    assert!(lex("{#\n  Some regular comment # this is an inline comment\n#}").is_eof());
}

#[test]
fn inline_comment_stops_at_carriage_return() {
    assert_eq!(repr("{{ a # c\r\n b }}").len(), 4);
}

fn docs(code: &str) -> Vec<(String, Option<String>)> {
    lex(code)
        .tokens()
        .iter()
        .map(|t| (t.to_string(), t.documentation().map(str::to_owned)))
        .collect()
}

#[test]
fn documentation_comments_attach_to_the_next_token() {
    let d = docs("{## doc ##}{{ y }}");
    assert_eq!(
        d[0],
        ("VAR_START_TYPE()".to_owned(), Some("doc".to_owned()))
    );
    assert_eq!(d[1].1, None);
    // asymmetric closing marker
    assert_eq!(docs("{## doc #}{{ y }}")[0].1.as_deref(), Some("doc"));
    let d = docs("{## doc ##}\n\n  {{ y }}");
    assert_eq!(d[0], ("TEXT_TYPE(\n  )".to_owned(), None));
    assert_eq!(d[1].1.as_deref(), Some("doc"));
    assert_eq!(
        docs("{## a ##}{## b ##}{{ y }}")[0].1.as_deref(),
        Some("a\nb")
    );
    assert_eq!(docs("{## a ##}text{{ y }}")[0].1.as_deref(), Some("a"));
    assert_eq!(docs("{##- doc -##}{{ y }}")[0].1.as_deref(), Some("doc"));
    assert_eq!(docs("{##~ doc ~##} {{ y }}")[0].1.as_deref(), Some("doc"));
}

#[test]
fn inline_documentation_comments() {
    let d = docs("{{ x\n## inline doc\n}}");
    assert_eq!(d[2].0, "VAR_END_TYPE()");
    assert_eq!(d[2].1.as_deref(), Some("inline doc"));
    assert_eq!(docs("{{ a ##\n}}")[2].1, None);
}

#[test]
fn documentation_is_dropped_by_verbatim_and_line_directives() {
    let d = docs("{## doc ##}{% verbatim %}x{% endverbatim %}{{ a }}");
    assert!(d.iter().all(|(_, doc)| doc.is_none()), "{d:?}");
    let d = docs("{## doc ##}{% line 4 %}{{ a }}");
    assert!(d.iter().all(|(_, doc)| doc.is_none()), "{d:?}");
}

#[test]
fn empty_comment_with_hash_terminated_closing_delimiter() {
    // "{##}" is an empty comment, not the start of a documentation comment
    assert!(lex("{##}").is_eof());
    assert_eq!(repr("{####}x"), strings(&["TEXT_TYPE(x)"]));
}

#[test]
fn custom_comment_delimiters() {
    let options = LexerOptions {
        tag_comment: ("<!--".into(), "-->".into()),
        ..LexerOptions::default()
    };
    let s = lex_with(options, "a<!-- c -->b");
    assert_eq!(s.to_string(), "TEXT_TYPE(a)\nTEXT_TYPE(b)\nEOF_TYPE()");
}
