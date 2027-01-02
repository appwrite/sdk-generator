//! Port of `Twig\Tests\TwigMacroTest` (argument binding of `TwigMacro::callLegacy()`).

use super::*;
use crate::ast::expr::constant_null;

fn sig(args: &[(&str, bool)], variadic: bool) -> MacroSig {
    MacroSig {
        name: "test".to_owned(),
        args: args
            .iter()
            .map(|(n, has_default)| MacroArg {
                name: (*n).to_owned(),
                default: constant_null(1),
                has_default: *has_default,
            })
            .collect(),
        variadic: variadic.then(|| "rest".to_owned()),
    }
}

fn args(items: &[(Key, &str)]) -> Array {
    let mut a = Array::new();
    for (k, v) in items {
        a.insert(k.clone(), Value::str(v));
    }
    a
}

fn pos(i: i64) -> Key {
    Key::Int(i)
}

fn named(n: &str) -> Key {
    Key::from_str_normalized(n)
}

fn plan(sig: &MacroSig, a: &Array) -> Result<CallPlan, String> {
    plan_call(sig, a, "index.twig", 7)
}

fn bound(p: &CallPlan) -> Vec<Option<String>> {
    p.values
        .iter()
        .map(|v| v.as_ref().map(|v| format!("{v:?}")))
        .collect()
}

fn str_of(v: &Option<Value>) -> Option<String> {
    match v {
        Some(Value::Str(s)) => Some(s.to_string()),
        _ => None,
    }
}

#[test]
fn positional_after_named_is_an_error() {
    let s = sig(&[("name", false)], false);
    let a = args(&[(named("name"), "a"), (pos(0), "b")]);
    assert_eq!(
        plan(&s, &a).unwrap_err(),
        "Positional arguments cannot be used after named arguments for macro \"test\"."
    );
    // an unknown name does not change the error, and no deprecation escapes
    let a = args(&[(named("unknown"), "a"), (pos(0), "b")]);
    assert!(
        plan(&s, &a)
            .unwrap_err()
            .starts_with("Positional arguments")
    );
}

#[test]
fn argument_defined_twice_is_an_error() {
    let s = sig(&[("name", false)], false);
    let a = args(&[(pos(0), "a"), (named("name"), "b")]);
    assert_eq!(
        plan(&s, &a).unwrap_err(),
        "Argument \"name\" is defined twice for macro \"test\"."
    );
}

#[test]
fn missing_required_argument_is_lenient_and_deprecated() {
    let s = sig(&[("name", false), ("value", true)], false);
    let p = plan(&s, &Array::new()).unwrap();
    assert_eq!(p.values, vec![None, None]);
    assert_eq!(
        p.deprecations,
        [
            "Not passing a value for the \"name\" argument of macro \"test\" is deprecated and the argument will be required in Twig 4.0; give it a default value in the macro definition or pass a value when calling it (in \"index.twig\" at line 7)."
        ]
    );
}

#[test]
fn extra_positional_goes_to_the_bucket_and_is_deprecated() {
    let s = sig(&[("name", false)], false);
    let p = plan(&s, &args(&[(pos(0), "a"), (pos(1), "b")])).unwrap();
    assert_eq!(str_of(&p.values[0]).as_deref(), Some("a"));
    assert_eq!(p.bucket.len(), 1);
    assert_eq!(
        p.deprecations,
        [
            "Passing more arguments than the macro \"test\" accepts is deprecated and will throw in Twig 4.0; declare a variadic argument (\"...name\") in the macro definition to accept extra arguments (in \"index.twig\" at line 7)."
        ]
    );
}

#[test]
fn unknown_named_argument_is_bucketed_and_deprecated() {
    let s = sig(&[("name", false)], false);
    let p = plan(&s, &args(&[(named("name"), "a"), (named("extra"), "b")])).unwrap();
    assert_eq!(p.bucket.get_str("extra"), Some(&Value::str("b")));
    assert_eq!(
        p.deprecations,
        [
            "Passing the unknown named argument \"extra\" to the macro \"test\" is deprecated and will throw in Twig 4.0; declare a variadic argument (\"...name\") in the macro definition to accept it (in \"index.twig\" at line 7)."
        ]
    );
}

#[test]
fn unknown_named_is_reported_even_when_the_count_matches() {
    let s = sig(&[("name", false), ("value", false)], false);
    let p = plan(&s, &args(&[(named("name"), "a"), (named("extra"), "b")])).unwrap();
    assert_eq!(p.deprecations.len(), 2);
    assert!(p.deprecations[0].starts_with("Not passing a value for the \"value\""));
    assert!(p.deprecations[1].starts_with("Passing the unknown named argument \"extra\""));
}

#[test]
fn named_arguments_covering_the_signature_bind_without_deprecations() {
    let s = sig(&[("context", false), ("value", false)], false);
    let p = plan(&s, &args(&[(named("value"), "b"), (named("context"), "a")])).unwrap();
    assert_eq!(str_of(&p.values[0]).as_deref(), Some("a"));
    assert_eq!(str_of(&p.values[1]).as_deref(), Some("b"));
    assert!(p.deprecations.is_empty() && p.bucket.is_empty());
}

#[test]
fn null_named_value_satisfies_a_required_argument() {
    let s = sig(&[("name", false)], false);
    let mut a = Array::new();
    a.insert(named("name"), Value::Null);
    let p = plan(&s, &a).unwrap();
    assert_eq!(p.values, vec![Some(Value::Null)]);
    assert!(p.deprecations.is_empty());
}

#[test]
fn skipped_optionals_keep_their_default_slot() {
    let s = sig(&[("name", false), ("value", true), ("type", true)], false);
    let p = plan(&s, &args(&[(named("name"), "a"), (named("type"), "x")])).unwrap();
    assert_eq!(bound(&p)[1], None);
    assert_eq!(str_of(&p.values[2]).as_deref(), Some("x"));
    assert!(p.deprecations.is_empty());
    // mixing a positional and a named argument
    let p = plan(&s, &args(&[(pos(0), "a"), (named("type"), "x")])).unwrap();
    assert_eq!(str_of(&p.values[0]).as_deref(), Some("a"));
    assert_eq!(p.values[1], None);
    assert!(p.deprecations.is_empty());
}

#[test]
fn variadic_macros_collect_extras_silently() {
    let s = sig(&[("name", false), ("value", true), ("type", true)], true);
    let p = plan(
        &s,
        &args(&[
            (pos(0), "a"),
            (named("type"), "submit"),
            (named("extra"), "value"),
        ]),
    )
    .unwrap();
    assert_eq!(p.bucket.get_str("extra"), Some(&Value::str("value")));
    assert!(p.deprecations.is_empty());
    let s = sig(&[("name", false)], true);
    let p = plan(
        &s,
        &args(&[(pos(0), "a"), (pos(1), "b"), (named("extra"), "c")]),
    )
    .unwrap();
    assert_eq!(p.bucket.len(), 2);
    assert!(p.deprecations.is_empty());
}

#[test]
fn signature_is_read_from_the_macro_node() {
    use crate::ast::{expr, stmt};
    let mut arguments = expr::array_expression(1);
    let key = expr::local_variable(Some("a"), 1).unwrap();
    expr::array_add_element(&mut arguments, constant_null(1), Some(key));
    let mut implicit = constant_null(1);
    implicit.set_attr("is_implicit", true);
    let key = expr::local_variable(Some("blocks"), 1).unwrap();
    expr::array_add_element(&mut arguments, implicit, Some(key));
    let node = stmt::macro_node("m", stmt::body(vec![], 1), arguments, 1, Some("rest")).unwrap();
    let s = MacroSig::from_node(&node);
    assert_eq!(s.name, "m");
    assert_eq!(s.bucket_name(), "rest");
    assert_eq!(s.args.len(), 2);
    assert!(s.args[0].has_default);
    assert_eq!(s.args[1].name, "blocks", "the reserved prefix is stripped");
    assert!(!s.args[1].has_default);
    let legacy = MacroSig::from_node(
        &stmt::macro_node(
            "n",
            stmt::body(vec![], 1),
            expr::array_expression(1),
            1,
            None,
        )
        .unwrap(),
    );
    assert_eq!(legacy.bucket_name(), "varargs");
}
