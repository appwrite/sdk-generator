use super::*;

fn operators(code: &str) -> Vec<String> {
    lex(code)
        .tokens()
        .iter()
        .filter(|t| t.token_type() == TokenType::Operator)
        .map(|t| t.str_value().to_owned())
        .collect()
}

#[test]
fn default_operator_order_matches_php_regex() {
    // order of the alternation in Lexer::getOperatorRegex() as dumped from PHP 8.5 / Twig 3.31.1
    let expected = [
        "starts with",
        "ends with",
        "has every",
        "has some",
        "matches",
        "not in",
        "is not",
        "b-xor",
        "b-and",
        "b-or",
        "not",
        "...",
        "? :",
        "xor",
        "and",
        "<=>",
        "===",
        "!==",
        "?:",
        "??",
        "or",
        "==",
        "!=",
        ">=",
        "<=",
        "in",
        "..",
        "//",
        "**",
        "is",
        "?.",
        "=>",
        "-",
        "+",
        "(",
        "<",
        ">",
        "~",
        "*",
        "/",
        "%",
        "?",
        "=",
        "|",
        ".",
        "[",
    ];
    let set = OperatorSet::default();
    let actual: Vec<&str> = set.tokens().collect();
    assert_eq!(actual, expected);
}

#[test]
fn symbolic_operators() {
    assert_eq!(
        operators("{{ a + b - c * d / e // f % g ** h ~ i }}"),
        ["+", "-", "*", "/", "//", "%", "**", "~"]
    );
    assert_eq!(
        operators("{{ a == b != c <=> d < e > f >= g <= h === i !== j }}"),
        ["==", "!=", "<=>", "<", ">", ">=", "<=", "===", "!=="]
    );
    assert_eq!(
        operators("{{ a ?? b ?: c ? d : e ?. f }}"),
        ["??", "?:", "?", "?."]
    );
    assert_eq!(operators("{{ a..b }}"), [".."]);
    assert_eq!(operators("{{ [...a] }}"), ["[", "..."]);
    assert_eq!(operators("{{ a => b }}"), ["=>"]);
}

#[test]
fn word_operators_with_whitespace_normalisation() {
    assert_eq!(operators("{{ a and b or c xor d }}"), ["and", "or", "xor"]);
    assert_eq!(
        operators("{{ a b-and b b-or c b-xor d }}"),
        ["b-and", "b-or", "b-xor"]
    );
    assert_eq!(operators("{{ a not   in b }}"), ["not in"]);
    assert_eq!(operators("{{ a not\nin b }}"), ["not in"]);
    assert_eq!(operators("{{ a ends\twith b }}"), ["ends with"]);
    assert_eq!(operators("{{ a starts with b }}"), ["starts with"]);
    assert_eq!(
        operators("{{ a has some b has every c matches d }}"),
        ["has some", "has every", "matches"]
    );
    assert_eq!(operators("{{ a is  not  defined }}"), ["is not"]);
    assert_eq!(operators("{{ a is defined }}"), ["is"]);
    assert_eq!(operators("{{ a ?  : b }}"), ["? :"]);
}

#[test]
fn elvis_variants() {
    assert_eq!(operators("{{ a ?: b }}"), ["?:"]);
    assert_eq!(operators("{{ a ? : b }}"), ["? :"]);
}

#[test]
fn word_operator_needs_a_delimiter_after_it() {
    assert_eq!(
        repr("{{ andy }}"),
        strings(&["VAR_START_TYPE()", "NAME_TYPE(andy)", "VAR_END_TYPE()"])
    );
    assert_eq!(
        repr("{{ ina }}"),
        strings(&["VAR_START_TYPE()", "NAME_TYPE(ina)", "VAR_END_TYPE()"])
    );
    assert_eq!(operators("{{ in(a) }}"), ["in", "("]);
    assert_eq!(operators("{{ in[a] }}"), ["in", "["]);
    assert_eq!(operators("{{ not{a} }}"), ["not"]);
    // at the very end of the input there is no delimiter: a name
    assert_eq!(
        repr("{{ and"),
        strings(&["VAR_START_TYPE()", "NAME_TYPE(and)"])
    );
}

#[test]
fn operator_ending_with_a_letter_at_the_end_of_a_line() {
    let mut s = lex("{{ 1 and\n0}}");
    expect(&mut s, TokenType::VarStart);
    assert_eq!(
        expect(&mut s, TokenType::Number).value(),
        &TokenValue::Int(1)
    );
    expect_value(&mut s, TokenType::Operator, "and");
}

#[test]
fn filter_and_attribute_named_after_operator() {
    // https://github.com/twigphp/Twig/issues/4767
    let mut s =
        lex("{{ 'foo'|and }}{{ 'bar' | and }}{{ foo.and }}{{ bar . and }}{{ foo and bar }}");
    for value in ["foo", "bar"] {
        expect(&mut s, TokenType::VarStart);
        expect_value(&mut s, TokenType::String, value);
        expect_value(&mut s, TokenType::Operator, "|");
        expect_value(&mut s, TokenType::Name, "and");
        expect(&mut s, TokenType::VarEnd);
    }
    for value in ["foo", "bar"] {
        expect(&mut s, TokenType::VarStart);
        expect_value(&mut s, TokenType::Name, value);
        expect_value(&mut s, TokenType::Operator, ".");
        expect_value(&mut s, TokenType::Name, "and");
        expect(&mut s, TokenType::VarEnd);
    }
    expect(&mut s, TokenType::VarStart);
    expect_value(&mut s, TokenType::Name, "foo");
    expect_value(&mut s, TokenType::Operator, "and");
    expect_value(&mut s, TokenType::Name, "bar");
    expect(&mut s, TokenType::VarEnd);
}

#[test]
fn operator_after_dot_or_pipe_with_line_breaks() {
    assert_eq!(repr("{{ foo.\nand }}")[3], "NAME_TYPE(and)");
    assert_eq!(repr("{{ a|\nin }}")[3], "NAME_TYPE(in)");
}

#[test]
fn overlapping_operator_tokens_and_aliases() {
    // the custom extension operators of PHP's testOverlappingOperatorTokensAndAliases
    let tokens: Vec<String> = crate::lexer::DEFAULT_OPERATOR_TOKENS
        .iter()
        .map(|s| (*s).to_owned())
        .chain(["custom", "shared", "custom not", "shared"].map(str::to_owned))
        .collect();
    let lexer = Lexer::with_operators(LexerOptions::default(), OperatorSet::new(tokens));
    let source = Source::new(
        "{{ custom not 1 }}{{ custom 1 }}{{ shared 1 }}{{ not false }}{{ 1 not in [2] }}",
        "index",
    );
    let stream = lexer.tokenize(&source).unwrap();
    // like PHP's test(OPERATOR_TYPE): "]" is punctuation but still tests as an operator
    let ops: Vec<&str> = stream
        .tokens()
        .iter()
        .filter(|t| t.test_type(TokenType::Operator))
        .map(Token::str_value)
        .collect();
    assert_eq!(
        ops,
        vec!["custom not", "custom", "shared", "not", "not in", "[", "]"]
    );
}

#[test]
fn literal_is_not_an_operator() {
    assert_eq!(
        repr("{{ literal }}"),
        strings(&["VAR_START_TYPE()", "NAME_TYPE(literal)", "VAR_END_TYPE()"])
    );
}

#[test]
fn operator_set_construction() {
    let set = OperatorSet::new(["b", "aa", "b", "  ", "c d"]);
    assert_eq!(set.tokens().collect::<Vec<_>>(), ["c d", "aa", "b"]);
    assert_eq!(
        OperatorSet::default(),
        OperatorSet::new(crate::lexer::DEFAULT_OPERATOR_TOKENS.iter().copied())
    );
}

#[test]
fn punctuation_and_operator_types() {
    // ( [ | . ? ?: are operators since Twig 3.21, the rest is punctuation
    assert_eq!(
        repr("{{ f(a)[b].c|d }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NAME_TYPE(f)",
            "OPERATOR_TYPE(()",
            "NAME_TYPE(a)",
            "PUNCTUATION_TYPE())",
            "OPERATOR_TYPE([)",
            "NAME_TYPE(b)",
            "PUNCTUATION_TYPE(])",
            "OPERATOR_TYPE(.)",
            "NAME_TYPE(c)",
            "OPERATOR_TYPE(|)",
            "NAME_TYPE(d)",
            "VAR_END_TYPE()",
        ])
    );
    assert_eq!(
        repr("{{ {a: 1, b: 2} }}"),
        strings(&[
            "VAR_START_TYPE()",
            "PUNCTUATION_TYPE({)",
            "NAME_TYPE(a)",
            "PUNCTUATION_TYPE(:)",
            "NUMBER_TYPE(1)",
            "PUNCTUATION_TYPE(,)",
            "NAME_TYPE(b)",
            "PUNCTUATION_TYPE(:)",
            "NUMBER_TYPE(2)",
            "PUNCTUATION_TYPE(})",
            "VAR_END_TYPE()",
        ])
    );
}
