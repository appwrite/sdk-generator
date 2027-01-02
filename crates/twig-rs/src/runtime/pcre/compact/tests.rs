use super::*;

fn req<'a>(body: &'a str, flags: &'a str, subject: &'a str) -> Request<'a> {
    Request {
        pattern: body,
        body,
        flags,
        match_limit: None,
        subject,
    }
}

fn m(body: &str, subject: &str) -> bool {
    run(&req(body, "", subject)).unwrap_or(false)
}

fn mf(body: &str, flags: &str, subject: &str) -> bool {
    run(&req(body, flags, subject)).unwrap_or(false)
}

fn err(body: &str, subject: &str) -> String {
    run(&req(body, "", subject))
        .err()
        .map(|e| e.raw_message().to_owned())
        .unwrap_or_default()
}

#[test]
fn literals_dot_and_anchors() {
    assert!(m("abc", "xabcx") && !m("abd", "xabcx"));
    assert!(m("^a.c$", "abc") && !m("^a.c$", "a\nc") && mf("^a.c$", "s", "a\nc"));
    assert!(mf("^b$", "m", "a\nb") && !m("^b$", "a\nb"));
    assert!(m("\\Aab\\z", "ab") && m("a\\Z", "a\n") && !m("a\\z", "a\n"));
    assert!(m("", "anything") && m("^$", ""));
}

#[test]
fn quantifiers() {
    assert!(m("^a*$", "") && m("^a+$", "aaa") && !m("^a+$", "") && m("^a?b$", "b"));
    assert!(m("^a{2,3}$", "aaa") && !m("^a{2,3}$", "aaaa") && !m("^a{2,3}$", "a"));
    assert!(m("^a{2}$", "aa") && m("^a{2,}$", "aaaa") && m("a{,3}", "a{,3}"));
    assert!(m("^(?:ab)*$", "ababab") && m("^<.+?>", "<a><b>"));
    assert!(m("^(a|ab)(c|bcd)$", "abcd"));
    assert!(m("^(a*)*$", "aaa") && m("^(a*)+$", "") && m("(|a)+b", "aab"));
    assert!(err("a**", "x").contains("quantifier does not follow"));
}

#[test]
fn lazy_possessive_atomic() {
    assert!(m("a+?b", "aab") && m("^a+?$", "aaa"));
    assert!(m("a++b", "aab") && !m("a++a", "aaa") && !m("^a*+a", "aaa"));
    assert!(m("(?>a+)b", "aab") && !m("(?>a+)ab", "aaab"));
    assert!(!m("(?>a|ab)c", "abc") && m("(?>ab|a)c", "abc"));
}

#[test]
fn classes() {
    assert!(m("^[a-c]+$", "abcabc") && !m("^[a-c]+$", "abd") && m("^[^a-c]$", "d"));
    assert!(m("[]a]", "]") && m("[^]a]", "b") && m("[\\]]", "]") && m("[a\\-z]", "-"));
    assert!(m("^[\\d.]+$", "1.5") && m("^[\\w-]+$", "a-b_1") && m("[\\s]", "\t"));
    assert!(m("^[[:alpha:]]+$", "abC") && !m("^[[:digit:]]$", "a") && m("[[:^digit:]]", "a"));
    assert!(m("[a-]", "-") && m("[-a]", "-") && m("[\\h]", "\t") && m("[\\D]", "a"));
    assert!(mf("^[a-c]+$", "i", "AbC") && mf("[^a]", "i", "b") && !mf("^[^a]$", "i", "A"));
    assert!(m("^\\p{L}+$", "héllo") && !m("^\\p{L}+$", "he1") && m("\\P{L}", "1"));
    assert!(m("^\\p{Han}+$", "中文") && m("\\p{Lu}", "aB") && m("[\\p{N}]", "٣"));
}

#[test]
fn escapes() {
    assert!(m("\\d+", "a12") && !m("\\D", "12") && m("\\w+", "é") && m("\\s", "\u{a0}"));
    assert!(m("\\bfoo\\b", "a foo b") && !m("\\bfoo\\b", "afoob") && m("\\Boo", "foo"));
    assert!(m("\\x41\\x{42}\\103", "ABC") && m("\\n\\t\\r", "\n\t\r") && m("\\.", "."));
    assert!(m("\\Qa.b\\E+", "a.bbb") && !m("\\Qa.b\\E", "axb") && m("\\h", " "));
    assert!(m("^\\d{3}-\\d{4}$", "555-1234") && m("\\Z", "") && m("\\N", "a"));
}

#[test]
fn flags_and_groups() {
    assert!(mf("ABC", "i", "xabcx") && mf("é", "i", "É") && mf("ß", "i", "ß"));
    assert!(mf("a b", "x", "ab") && mf("a # c\n b", "x", "ab") && !mf("a b", "x", "a b"));
    assert!(m("(?i)abc", "ABC") && m("a(?i)b", "aB") && !m("a(?i)b", "AB"));
    assert!(m("(?i:a)b", "Ab") && !m("(?i:a)b", "AB") && m("(?-i)a", "a"));
    assert!(m("(?:a)(?i)b", "aB") && m("(?#comment)a", "a") && m("(?<n>a)\\k<n>", "aa"));
    assert!(m("(?P<n>a)\\k{n}", "aa") && m("(?'n'a)\\g{n}", "aa") && m("(a)(b)\\g{-1}", "abb"));
    assert!(m("(?s).", "\n") && mf("(?m)^b", "", "a\nb") && m("(?x) a b", "ab"));
}

#[test]
fn backreferences() {
    assert!(m("(a)\\1", "aa") && !m("(a)\\1", "ab") && m("(a|b)\\1", "bb"));
    assert!(mf("(a)\\1", "i", "aA") && !m("(a)?\\1b", "b") && m("^(.)(.).?\\2\\1$", "abba"));
    assert!(!m("^(a)|b\\1", "b"));
}

#[test]
fn lookaround() {
    assert!(m("a(?=b)", "ab") && !m("a(?=b)", "ac") && m("a(?!b)", "ac") && !m("^a(?!b)", "ab"));
    assert!(m("(?<=a)b", "ab") && !m("(?<=a)b", "cb") && m("(?<!a)b", "b") && !m("(?<!a)b", "ab"));
    assert!(m("(?<=ab|c)d", "abd") && m("(?<=ab|c)d", "cd") && m("(?<=é)x", "éx"));
    assert!(m("(?=(a))\\1", "a") && m("^(?=.*\\d)(?=.*[a-z]).{4,}$", "ab12"));
    assert!(err("(?<=a+)b", "ab").contains("lookbehind assertion is not fixed length"));
    assert!(!m("a(*FAIL)", "a") && !m("a(*F)", "a"));
}

#[test]
fn syntax_errors() {
    for bad in [
        "(", ")", "[a", "*a", "a{2,1}", "\\", "\\1", "(?<n", "[b-a]", "\\y", "+",
    ] {
        assert!(
            err(bad, "x").contains("is not valid"),
            "{bad}: {}",
            err(bad, "x")
        );
    }
    assert!(err("(", "x").contains("missing closing parenthesis"));
    assert!(err("a)", "x").contains("unmatched closing parenthesis"));
    assert!(err("\\k<zz>", "x").contains("non-existent subpattern"));
    assert!(m("a{", "a{") && m("a{x}", "a{x}"));
}

#[test]
fn unsupported_is_not_implemented() {
    for p in [
        "a(*SKIP)b",
        "(?R)",
        "(?1)",
        "\\R",
        "\\p{Greek}",
        "(?|a)",
        "(?(1)a)",
    ] {
        let e = run(&req(p, "", "a")).err();
        assert!(
            e.is_some_and(|e| e.kind() == crate::error::ErrorKind::NotImplemented),
            "{p}"
        );
    }
}

#[test]
fn budget() {
    let subject = format!("{}X", "a".repeat(40));
    let e = err("^(?:(a+)\\1?)+$", &subject);
    assert!(e.contains("Backtrack limit exhausted"), "{e}");
    let mut r = req("^(a+)+$", "", "aX");
    r.match_limit = Some(1);
    assert!(
        run(&r)
            .err()
            .is_some_and(|e| e.raw_message().contains("Backtrack limit"))
    );
    // Long inputs do not overflow the stack or the budget.
    let long = "ab".repeat(200_000);
    assert!(m("^(a|b)*$", &long) && m("b$", &long));
    assert!(!m("^(?:a|b)*c", &long));
}

#[test]
fn empty_loops_terminate() {
    assert!(m("^(?:a?)*$", "aaa") && m("^(?:(?=a)|b)*$", "bb") && m("^(?:)*$", ""));
    assert!(m("^(a*?)*$", "aa") && m("(?:\\b)+a", "a"));
}

#[test]
fn oversized_patterns_are_not_retained_by_the_program_cache() {
    let cached = |body: &str| PROGRAM_CACHE.with(|c| c.borrow().iter().any(|(b, _, _)| b == body));
    let big = format!("cache-probe{}", "a".repeat(MAX_CACHED_PATTERN_BYTES));
    assert!(m(&big, &big) && !cached(&big));
    let wide = format!("cache-probe(?:{}){{50}}", "a".repeat(100));
    assert!(m(&wide, &format!("cache-probe{}", "a".repeat(5_000))) && !cached(&wide));
    assert!(m("cache-probe", "cache-probe") && cached("cache-probe"));
}
