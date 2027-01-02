use super::*;

fn m(p: &str, s: &str) -> bool {
    matches(p, s, DEFAULT_BACKTRACK_LIMIT).unwrap_or(false)
}

fn err(p: &str, s: &str) -> String {
    matches(p, s, DEFAULT_BACKTRACK_LIMIT)
        .err()
        .map(|e| e.raw_message().to_owned())
        .unwrap_or_default()
}

#[test]
fn basic_matching() {
    assert!(m("/^a.c$/", "abc"));
    assert!(m("/ABC/i", "xabcx"));
    assert!(!m("#^x#", "abc"));
    assert!(m("{^a}", "abc"));
}

#[test]
fn flags_classes_and_escapes() {
    assert!(m("/^a.c$/s", "a\nc"));
    assert!(m("/^b$/m", "a\nb"));
    assert!(m("/a b/x", "ab"));
    assert!(m("/[]a]/", "]"));
    assert!(m("/[^]a]/", "b"));
    assert!(m("/\\d+\\Z/", "12\n"));
    assert!(m("/\\h/", " ") && m("/[\\h]/", "\t"));
    assert!(m("/[\\]]/", "]"));
    assert!(m("(a)", "a") && m("[a]", "a") && m("<a>", "a"));
    assert!(m("/é/u", "é") && m("/a/D", "a") && m("/a/U", "a") && m("/a/S", "a") && m("/a/A", "a"));
    assert!(matches("/(?:a)(?i)b/", "aB", DEFAULT_BACKTRACK_LIMIT).is_ok());
    assert!(matches("/a\\", "a", DEFAULT_BACKTRACK_LIMIT).is_err());
}

#[test]
fn fancy_constructs_are_supported() {
    assert!(m("/(a)\\1/", "aa") && !m("/(a)\\1/", "ab"));
    assert!(m("/a(?=b)/", "ab") && !m("/a(?=b)/", "ac"));
    assert!(m("/(?<=a)b/", "ab") && m("/(?<!a)b/", "b"));
    assert!(m("/(?>a+)b/", "aab"));
    assert!(m("/a++b/", "aab") && !m("/a++a/", "aaa"));
    assert!(!m("/a(*FAIL)/", "a") && !m("/a(*F)/", "a"));
}

#[test]
fn delimiter_and_modifier_errors() {
    assert!(err("abc", "x").contains("Delimiter must not be alphanumeric"));
    assert!(err("", "x").contains("Delimiter"));
    assert!(err("/abc", "x").contains("No ending delimiter '/'"));
    assert!(err("/a/Q", "x").contains("Unknown modifier 'Q'"));
    assert!(err("/(/", "x").contains("is not valid"));
}

#[test]
fn unsupported_verbs_are_not_implemented() {
    for p in [
        "/a(*SKIP)b/",
        "/(*LIMIT_DEPTH=3)a/",
        "/(*CRLF)a/",
        "/(*LIMIT_MATCH=x)a/",
    ] {
        let e = matches(p, "a", DEFAULT_BACKTRACK_LIMIT).err();
        assert!(
            e.is_some_and(|e| e.kind() == crate::error::ErrorKind::NotImplemented
                || e.raw_message().contains("not valid")),
            "{p}"
        );
    }
}

#[test]
fn leading_settings_without_effect() {
    assert!(m("/(*UTF8)(*UCP)(*NO_JIT)é/", "é"));
    assert!(m("/(*LIMIT_MATCH=100000)^(a+)+$/", "aaa"));
}

#[test]
fn match_limit_reports_backtrack_exhaustion() {
    let e = err("~(*LIMIT_MATCH=1)^(a+)+$~", "aX");
    assert_eq!(
        e,
        "Regexp \"~(*LIMIT_MATCH=1)^(a+)+$~\" passed to \"matches\" failed: Backtrack limit exhausted."
    );
}

#[test]
fn default_backtrack_limit_applies_to_catastrophic_patterns() {
    let subject = format!("{}X", "a".repeat(40));
    let e = err("/^(?:(a+)\\1?)+$/", &subject);
    assert!(e.contains("Backtrack limit exhausted"), "{e}");
}

#[test]
fn utf8_flag_detection() {
    assert!(has_utf8_flag("/a/u") && !has_utf8_flag("/a/i") && !has_utf8_flag(""));
    assert!(has_utf8_flag("(a)u"));
}
#[test]
fn host_and_inline_limits_can_only_reduce_the_budget() {
    let pattern = "/^(a+)+$/";
    let subject = "aX";
    assert!(matches(pattern, subject, DEFAULT_BACKTRACK_LIMIT).is_ok());
    assert!(
        matches(pattern, subject, 1)
            .err()
            .is_some_and(|e| e.raw_message().contains("Backtrack limit exhausted"))
    );
    assert!(
        matches("/(*LIMIT_MATCH=1000000)^(a+)+$/", subject, 1)
            .err()
            .is_some_and(|e| e.raw_message().contains("Backtrack limit exhausted"))
    );
    assert!(
        matches("/(*LIMIT_MATCH=1)^(a+)+$/", subject, 10_000)
            .err()
            .is_some_and(|e| e.raw_message().contains("Backtrack limit exhausted"))
    );
}
