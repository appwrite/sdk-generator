use super::*;
use crate::value::{Array, Value};

fn invoke(value: &UnicodeString, method: &str, args: &[Value]) -> Value {
    value
        .call_method(method, args)
        .and_then(Result::ok)
        .unwrap_or_else(|| panic!("{method}"))
}

fn text(value: Value) -> String {
    match value {
        Value::Object(object) => object
            .as_any()
            .downcast_ref::<UnicodeString>()
            .map(|s| s.0.clone())
            .unwrap_or_default(),
        Value::Str(value) => value.to_string(),
        _ => String::new(),
    }
}

fn check(value: &UnicodeString, method: &str, args: &[Value], expected: &str) {
    assert_eq!(text(invoke(value, method, args)), expected);
}

#[test]
fn chainable_case_and_character_methods() {
    let value = UnicodeString("  XMLParser café-name 42!  ".into());
    check(&value, "trim", &[], "XMLParser café-name 42!");
    check(&value, "camel", &[], "xmlParserCaféName42");
    check(&value, "snake", &[], "xml_parser_café_name_42");
    check(
        &value,
        "title",
        &[Value::Bool(true)],
        "  XMLParser Café-Name 42!  ",
    );
    check(
        &UnicodeString("hello WORLD".into()),
        "title",
        &[],
        "Hello WORLD",
    );
    check(&UnicodeString("éß".into()), "upper", &[], "ÉSS");
    check(&UnicodeString("ÉSS".into()), "lower", &[], "éss");
    assert!(value.has_method("uPpEr") && !value.has_method("missing"));
    let trimmed = invoke(&value, "trim", &[]);
    let Value::Object(object) = trimmed else {
        panic!("trim should return an object")
    };
    let trimmed = object
        .as_any()
        .downcast_ref::<UnicodeString>()
        .unwrap_or_else(|| panic!("wrong type"));
    assert_eq!(
        invoke(trimmed, "toString", &[]),
        Value::from("XMLParser café-name 42!")
    );
    check(
        trimmed,
        "truncate",
        &[Value::from(12), Value::from("..."), Value::Bool(false)],
        "XMLParser...",
    );
}

#[test]
fn trim_slice_replace_predicates_and_length() {
    let value = UnicodeString("  héllo  ".into());
    check(&value, "trimStart", &[], "héllo  ");
    check(&value, "trimEnd", &[Value::from(" ")], "  héllo");
    check(&value, "slice", &[Value::from(-4)], "lo  ");
    check(
        &UnicodeString("aé日z".into()),
        "slice",
        &[Value::from(1), Value::from(2)],
        "é日",
    );
    check(
        &value,
        "replace",
        &[Value::from("ll"), Value::from("y")],
        "  héyo  ",
    );
    assert_eq!(
        invoke(&value, "startsWith", &[Value::from("  hé")]),
        Value::Bool(true)
    );
    assert_eq!(
        invoke(&value, "endsWith", &[Value::from("  ")]),
        Value::Bool(true)
    );
    assert_eq!(
        invoke(&value, "containsAny", &[Value::from("hé")]),
        Value::Bool(true)
    );
    let needles = Value::array(Array::from_list([Value::from("none"), Value::from("llo")]));
    assert_eq!(invoke(&value, "containsAny", &[needles]), Value::Bool(true));
    assert_eq!(invoke(&value, "length", &[]), Value::Int(9));
}

#[test]
fn truncation_wrapping_and_named_arguments() {
    let value = UnicodeString("one two three".into());
    check(
        &value,
        "truncate",
        &[Value::from(5), Value::from("…"), Value::Bool(false)],
        "one…",
    );
    check(&value, "wordwrap", &[Value::from(5)], "one\ntwo\nthree");
    check(
        &UnicodeString("abcdefgh".into()),
        "wordwrap",
        &[Value::from(3), Value::from("|"), Value::Bool(true)],
        "abc|def|gh",
    );
    assert_eq!(
        value.method_params("TrUnCaTe"),
        Some(vec!["length".into(), "ellipsis".into(), "cut".into()])
    );
    assert_eq!(value.method_params("endsWith"), Some(vec!["suffix".into()]));
    assert_eq!(value.method_params("missing"), None);
}

#[test]
fn unicode_behavior_regression_rows() {
    #[derive(Clone, Copy)]
    enum Expected {
        Text(&'static str),
        Bool(bool),
        Int(i64),
    }

    let cases: &[(&str, &str, Vec<Value>, Expected)] = &[
        (
            "abcdef",
            "truncate",
            vec![Value::from(5), Value::from("...")],
            Expected::Text("ab..."),
        ),
        (
            "abcdef",
            "truncate",
            vec![Value::from(2), Value::from("...")],
            Expected::Text("ab"),
        ),
        (
            "abc",
            "replace",
            vec![Value::from(""), Value::from("x")],
            Expected::Text("abc"),
        ),
        (
            "abc",
            "startsWith",
            vec![Value::from("")],
            Expected::Bool(false),
        ),
        (
            "abc",
            "endsWith",
            vec![Value::from("")],
            Expected::Bool(false),
        ),
        (
            "abc",
            "containsAny",
            vec![Value::from("")],
            Expected::Bool(false),
        ),
        (
            "\0\u{feff}\u{a0} text \u{a0}\u{feff}\0",
            "trim",
            vec![],
            Expected::Text("text"),
        ),
        (
            "\0\u{feff}\u{a0} text",
            "trimStart",
            vec![],
            Expected::Text("text"),
        ),
        (
            "text \u{a0}\u{feff}\0",
            "trimEnd",
            vec![],
            Expected::Text("text"),
        ),
        ("e\u{301}", "length", vec![], Expected::Int(1)),
        ("👩‍👩‍👧‍👦", "length", vec![], Expected::Int(1)),
        ("🇺🇸", "length", vec![], Expected::Int(1)),
        ("각", "length", vec![], Expected::Int(1)),
        ("❤️", "length", vec![], Expected::Int(1)),
        (
            "A👩🏽‍🚀Z",
            "slice",
            vec![Value::from(1), Value::from(1)],
            Expected::Text("👩🏽‍🚀"),
        ),
        (
            "e\u{301}abcd",
            "truncate",
            vec![Value::from(4), Value::from("...")],
            Expected::Text("e\u{301}..."),
        ),
        (
            "e\u{301}a",
            "wordwrap",
            vec![Value::from(1), Value::from("|"), Value::Bool(true)],
            Expected::Text("e\u{301}|a"),
        ),
    ];
    for (input, method, args, expected) in cases {
        let actual = invoke(&UnicodeString((*input).into()), method, args);
        match expected {
            Expected::Text(expected) => assert_eq!(text(actual), *expected, "{method}: {input:?}"),
            Expected::Bool(expected) => {
                assert_eq!(actual, Value::Bool(*expected), "{method}: {input:?}")
            }
            Expected::Int(expected) => {
                assert_eq!(actual, Value::Int(*expected), "{method}: {input:?}")
            }
        }
    }
}

#[test]
fn long_unbroken_wordwrap_is_linear() {
    use std::time::{Duration, Instant};

    let input = "a".repeat(100_000);
    let started = Instant::now();
    let wrapped = text(invoke(
        &UnicodeString(input),
        "wordwrap",
        &[Value::from(1), Value::from("|"), Value::Bool(true)],
    ));
    assert!(started.elapsed() < Duration::from_secs(1));
    assert_eq!(wrapped, format!("{}a", "a|".repeat(99_999)));
}
