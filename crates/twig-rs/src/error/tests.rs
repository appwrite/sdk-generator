use super::*;

#[test]
fn display_moves_trailing_punctuation_behind_location() {
    let src = Source::new("", "index.twig");
    let e = Error::syntax("Unclosed \"block\".")
        .at_line(3)
        .in_source(&src);
    assert_eq!(
        e.to_string(),
        "Unclosed \"block\" in \"index.twig\" at line 3."
    );
    let e = Error::syntax("Unexpected \")\"")
        .at_line(1)
        .at_column(Some(9))
        .in_source(&src);
    assert_eq!(
        e.to_string(),
        "Unexpected \")\" in \"index.twig\" at line 1 column 9"
    );
    let e = Error::runtime("Is it broken?").at_line(2).in_template("x");
    assert_eq!(e.to_string(), "Is it broken in \"x\" at line 2?");
}

#[test]
fn display_without_line_or_name() {
    assert_eq!(
        Error::loader("Unable to find template.").to_string(),
        "Unable to find template."
    );
    // line 0 and unnamed/"0" templates are not rendered, like in PHP
    let e = Error::syntax("Oops.").at_line(0).in_template("0");
    assert_eq!(e.to_string(), "Oops.");
    let e = Error::syntax("Oops.").at_line(4).in_template("");
    assert_eq!(e.to_string(), "Oops at line 4.");
    // a column without a line is not rendered
    assert_eq!(Error::syntax("Oops").at_column(Some(3)).to_string(), "Oops");
}

#[test]
fn accessors_and_setters() {
    let src = Source::with_path("", "n", "/tmp/n.twig");
    let mut e = Error::new(ErrorKind::Security, "denied").in_source(&src);
    assert_eq!(e.kind(), ErrorKind::Security);
    assert!(!e.is_syntax());
    assert_eq!(e.template_name(), Some("n"));
    assert_eq!(e.template_path(), Some("/tmp/n.twig"));
    assert_eq!(e.template_line(), None);
    e.set_template_line(Some(7));
    e.set_template_column(Some(2));
    assert_eq!((e.template_line(), e.template_column()), (Some(7), Some(2)));
    assert_eq!(e.message(), "denied in \"n\" at line 7 column 2");
    e.append_message(" more");
    assert_eq!(e.raw_message(), "denied more");
    e.set_source(None);
    assert_eq!(e.template_name(), None);
    assert_eq!(e.template_path(), None);
    let e: Box<dyn std::error::Error> = Box::new(Error::syntax("x"));
    assert_eq!(e.to_string(), "x");
}

#[test]
fn constructors_and_php_classes() {
    assert_eq!(
        Error::syntax("").kind().php_class(),
        "Twig\\Error\\SyntaxError"
    );
    assert_eq!(
        Error::runtime("").kind().php_class(),
        "Twig\\Error\\RuntimeError"
    );
    assert_eq!(
        Error::loader("").kind().php_class(),
        "Twig\\Error\\LoaderError"
    );
    assert_eq!(
        Error::security("").kind().php_class(),
        "Twig\\Sandbox\\SecurityError"
    );
}

#[test]
fn levenshtein_matches_php() {
    assert_eq!(levenshtein("", ""), 0);
    assert_eq!(levenshtein("abc", ""), 3);
    assert_eq!(levenshtein("", "abc"), 3);
    assert_eq!(levenshtein("kitten", "sitting"), 3);
    assert_eq!(levenshtein("foobar", "fobar"), 1);
}

#[test]
fn suggestions_are_sorted_and_filtered() {
    let mut e = Error::syntax("Unknown \"uper\" filter.");
    e.add_suggestions("uper", &["lower", "upper", "super", "length", "uper2"]);
    assert_eq!(
        e.raw_message(),
        "Unknown \"uper\" filter. Did you mean \"upper\", \"super\", \"uper2\"?"
    );
    let mut e = Error::syntax("x");
    e.add_suggestions("zzzz", &["abcd"]);
    assert_eq!(e.raw_message(), "x");
    // substring match qualifies even when far away; duplicates collapse
    let mut e = Error::syntax("x");
    e.add_suggestions("ab", &["xxabxx", "xxabxx"]);
    assert_eq!(e.raw_message(), "x Did you mean \"xxabxx\"?");
}
