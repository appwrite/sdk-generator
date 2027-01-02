//! Edge cases of the expression parsers: literals, calls, tests, arrows, errors.

use super::helpers::*;
use crate::ast::{Attr, Node, NodeKind as K, expr};
use crate::env::Environment;

fn env() -> Environment {
    let mut env = plain_env();
    ensure(
        &mut env,
        &["upper", "abs", "default", "slice", "join"],
        &["max", "range"],
        &["null", "empty", "defined", "divisible by", "same as", "odd"],
    );
    env
}

fn ok(expression: &str) -> Node {
    parse_expr(&env(), expression)
}

fn err(template: &str) -> String {
    parse_error(&env(), template).message()
}

#[track_caller]
fn assert_errors(rows: &[(&str, &str)]) {
    for (template, expected) in rows {
        assert_eq!(&err(template), expected, "{template}");
    }
}

#[test]
fn literals() {
    let rows: Vec<(&str, K, Attr)> = vec![
        ("true", K::ConstantExpression, Attr::Bool(true)),
        ("TRUE", K::ConstantExpression, Attr::Bool(true)),
        ("false", K::ConstantExpression, Attr::Bool(false)),
        ("FALSE", K::ConstantExpression, Attr::Bool(false)),
        ("none", K::ConstantExpression, Attr::Null),
        ("NONE", K::ConstantExpression, Attr::Null),
        ("null", K::ConstantExpression, Attr::Null),
        ("NULL", K::ConstantExpression, Attr::Null),
        ("12", K::ConstantExpression, Attr::Int(12)),
        ("1.5", K::ConstantExpression, Attr::Float(1.5)),
        ("'a'", K::ConstantExpression, Attr::Str("a".into())),
    ];
    for (template, kind, value) in rows {
        let node = ok(template);
        assert_eq!(node.kind(), kind, "{template}");
        assert_eq!(node.attr("value"), Some(&value), "{template}");
    }
    assert_eq!(ok("foo").kind(), K::ContextVariable);
}

#[test]
fn string_operators_are_variable_names_in_literal_context() {
    for name in ["not", "and", "or", "in", "matches", "starts", "b_and"] {
        // `{{ [a, name] }}`: the second element cannot be an operator
        let node = parse_expr(&env(), &format!("[{name}]"));
        assert_eq!(node.kind(), K::ArrayExpression, "{name}");
    }
    let node = ok("{in: 1, matches: 2}");
    let keys: Vec<_> = expr::array_pairs(&node)
        .iter()
        .map(|(k, _)| k.attr("value").cloned())
        .collect();
    assert_eq!(
        keys,
        vec![
            Some(Attr::Str("in".into())),
            Some(Attr::Str("matches".into()))
        ]
    );
}

#[test]
fn mapping_keys() {
    let node = ok("{a: 1, 'b': 2, 3: 4, (1 + 2): 5, c}");
    let pairs = expr::array_pairs(&node);
    assert_eq!(pairs.len(), 5);
    assert_eq!(pairs[0].0.attr("value"), Some(&Attr::Str("a".into())));
    assert_eq!(pairs[2].0.attr("value"), Some(&Attr::Int(3)));
    assert_eq!(pairs[3].0.kind(), K::AddBinary);
    assert_eq!(pairs[4].1.kind(), K::ContextVariable);
}

#[test]
fn literal_syntax_errors() {
    assert_errors(&[
        (
            "{{ [1 2] }}",
            "A sequence element must be followed by a comma. Unexpected token \"number\" of value \"2\" (\"punctuation\" expected with value \",\") in \"index\" at line 1 column 7.",
        ),
        (
            "{{ {a: 1 b: 2} }}",
            "A mapping value must be followed by a comma. Unexpected token \"name\" of value \"b\" (\"punctuation\" expected with value \",\") in \"index\" at line 1 column 10.",
        ),
        (
            "{{ {a 1} }}",
            "A mapping key must be followed by a colon (:). Unexpected token \"number\" of value \"1\" (\"punctuation\" expected with value \":\") in \"index\" at line 1 column 7.",
        ),
        (
            "{{ {[1]: 1} }}",
            "A mapping key must be a quoted string, a number, a name, or an expression enclosed in parentheses (unexpected token \"operator\" of value \"[\" in \"index\" at line 1.",
        ),
        (
            "{{ }}",
            "Unexpected token \"end of print statement\" of value \"\" in \"index\" at line 1.",
        ),
        (
            "{{ ) }}",
            "Unexpected \")\" in \"index\" at line 1 column 4.",
        ),
    ]);
}

#[test]
fn unclosed_brackets_are_lexer_errors() {
    for (template, expected) in [
        ("{{ [1, 2 }}", "Unclosed \"[\" in \"index\" at line 1."),
        (
            "{{ {a: 1 }}",
            "Unexpected \"}\" in \"index\" at line 1 column 11.",
        ),
        ("{{ (1 }}", "Unclosed \"(\" in \"index\" at line 1."),
    ] {
        assert_eq!(err(template), expected, "{template}");
    }
}

#[test]
fn attribute_access_forms() {
    for (template, call, null_safe) in [
        ("a.b", "any", false),
        ("a?.b", "any", true),
        ("a.b()", "method", false),
        ("a.(b)", "any", false),
        ("a.0", "any", false),
        ("a['b']", "array", false),
        ("a.not", "any", false),
    ] {
        let node = ok(template);
        assert_eq!(node.kind(), K::GetAttrExpression, "{template}");
        assert_eq!(
            node.attr("type"),
            Some(&Attr::Str(call.into())),
            "{template}"
        );
        assert_eq!(node.flag("null_safe"), null_safe, "{template}");
    }
    assert_errors(&[
        (
            "{{ a.'b' }}",
            "Expected name or number, got value \"b\" of type \"string\" in \"index\" at line 1.",
        ),
        ("{{ a.(b }}", "Unclosed \"(\" in \"index\" at line 1."),
    ]);
}

#[test]
fn slices() {
    for (template, args) in [("a[1:2]", 2), ("a[:2]", 2), ("a[1:]", 2), ("a[:]", 2)] {
        let node = ok(template);
        assert_eq!(node.kind(), K::FilterExpression, "{template}");
        assert_eq!(
            child(&node, "filter").attr("value"),
            Some(&Attr::Str("slice".into())),
            "{template}"
        );
        assert_eq!(child(&node, "arguments").len(), args, "{template}");
    }
    assert!(parse_error(&env(), "{{ a[1 }}").is_syntax());
}

#[test]
fn arguments_positional_named_and_spread() {
    let node = ok("max(1, a: 2, b = 3, ...rest)");
    let args = child(&node, "arguments");
    let keys: Vec<&str> = args.children().iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, vec!["0", "a", "b", "1"]);
    assert_eq!(args.children()[3].1.kind(), K::SpreadUnary);
    let node = ok("max(1, 2,)");
    assert_eq!(child(&node, "arguments").len(), 2);
    let node = ok("max(a: 1, a: 2)");
    assert_eq!(child(&node, "arguments").len(), 1);
    assert_errors(&[
        (
            "{{ max(...a, 1) }}",
            "Normal arguments must be placed before argument unpacking in \"index\" at line 1.",
        ),
        (
            "{{ max(1 + 2: 3) }}",
            "A parameter name must be a string, \"Twig\\Node\\Expression\\Binary\\AddBinary\" given in \"index\" at line 1.",
        ),
        (
            "{{ max(1 2) }}",
            "Arguments must be separated by a comma. Unexpected token \"number\" of value \"2\" (\"punctuation\" expected with value \",\") in \"index\" at line 1 column 10.",
        ),
        (
            "{{ 1|upper 2 }}",
            "Unexpected token \"number\" of value \"2\" (\"end of print statement\" expected) in \"index\" at line 1 column 12.",
        ),
    ]);
}

#[test]
fn function_call_errors() {
    assert_errors(&[
        (
            "{{ 1() }}",
            "Function name must be an identifier in \"index\" at line 1.",
        ),
        (
            "{{ nope() }}",
            "Unknown \"nope\" function in \"index\" at line 1.",
        ),
    ]);
}

#[test]
fn filters_with_and_without_arguments() {
    let node = ok("a|upper|join(',')");
    assert_eq!(node.kind(), K::FilterExpression);
    assert_eq!(child(&node, "arguments").len(), 1);
    assert_eq!(child(&node, "node").kind(), K::FilterExpression);
    assert_eq!(
        child(child(&node, "node"), "arguments").kind(),
        K::EmptyNode
    );
    assert!(parse_error(&env(), "{{ a|1 }}").is_syntax());
}

#[test]
fn tests_with_and_without_arguments() {
    for (template, name) in [
        ("a is null", "null"),
        ("a is empty", "empty"),
        ("a is divisible by(3)", "divisible by"),
        ("a is divisible by 3", "divisible by"),
        ("a is same as(b)", "same as"),
        ("a is odd", "odd"),
    ] {
        let node = ok(template);
        assert!(
            matches!(node.attr("twig_callable"), Some(Attr::Test(t)) if t.name() == name),
            "{template}: {:?}",
            node.attr("twig_callable")
        );
    }
    let node = ok("a is not null");
    assert_eq!(node.kind(), K::NotUnary);
    assert_eq!(child(&node, "node").kind(), K::NullTest);
    assert_eq!(ok("a is defined").kind(), K::DefinedTest);
    assert!(parse_error(&env(), "{{ a is }}").is_syntax());
}

#[test]
fn defined_test_on_a_from_imported_macro() {
    let m = module(&env(), "{% from 'm' import foo %}{{ foo is defined }}");
    let test = child(child(body0(&m), "1"), "expr");
    assert_eq!(test.kind(), K::DefinedTest);
    assert_eq!(child(test, "node").kind(), K::MacroReferenceExpression);
}

#[test]
fn ternary_forms() {
    assert_eq!(ok("a ? b : c").kind(), K::ConditionalTernary);
    let node = ok("a ? b");
    assert_eq!(
        child(&node, "right").attr("value"),
        Some(&Attr::Str(String::new()))
    );
    assert_eq!(ok("a ?: b").kind(), K::ElvisBinary);
    assert_eq!(ok("a ?? b").kind(), K::NullCoalesceBinary);
}

#[test]
fn arrow_functions() {
    let mut e = env();
    ensure(&mut e, &["map", "reduce"], &[], &[]);
    for template in [
        "x => x + 1",
        "(x) => x + 1",
        "(x, y) => x + y",
        "(x, y, z) => 1",
    ] {
        let node = parse_expr(&e, &format!("items|map({template})"));
        let arrow = child(child(&node, "arguments"), "0");
        assert_eq!(arrow.kind(), K::ArrowFunctionExpression, "{template}");
        assert_eq!(
            child(arrow, "names").kind(),
            K::ListExpression,
            "{template}"
        );
    }
    let rows = [
        (
            "{{ items|map((x, 1) => x) }}",
            "Unexpected token \"number\" of value \"1\" (\"name\" expected) in \"index\" at line 1 column 18.",
        ),
        (
            "{{ (x, y) }}",
            "A list of variables must be followed by an arrow in \"index\" at line 1.",
        ),
        (
            "{{ (a.b) => 1 }}",
            "A list must only contain variables in \"index\" at line 1.",
        ),
        (
            "{{ (a b) }}",
            "An opened parenthesis is not properly closed. Unexpected token \"name\" of value \"b\" (\"punctuation\" expected with value \")\") in \"index\" at line 1 column 7.",
        ),
    ];
    for (template, expected) in rows {
        let mut e = plain_env();
        ensure(&mut e, &["map"], &[], &[]);
        assert_eq!(parse_error(&e, template).message(), expected, "{template}");
    }
    assert!(parse_error(&e, "{{ 1 => 2 }}").is_syntax());
}

#[test]
fn assignment_expressions() {
    assert_eq!(ok("(a = 1)").kind(), K::SetBinary);
    assert_eq!(ok("([a, b] = c)").kind(), K::SequenceDestructuringSetBinary);
    assert_eq!(
        ok("({a, b: c} = d)").kind(),
        K::ObjectDestructuringSetBinary
    );
    assert_errors(&[
        (
            "{{ 1 = 2 }}",
            "Cannot assign to \"Twig\\Node\\Expression\\ConstantExpression\", only variables can be assigned in \"index\" at line 1.",
        ),
        (
            "{{ [1] = a }}",
            "Cannot assign to \"Twig\\Node\\Expression\\ConstantExpression\", only variables can be assigned in sequence destructuring in \"index\" at line 1.",
        ),
        (
            "{{ {a: 1} = a }}",
            "Cannot assign to \"Twig\\Node\\Expression\\ConstantExpression\", only variables can be assigned in object/mapping destructuring in \"index\" at line 1.",
        ),
    ]);
}

#[test]
fn unary_operators() {
    for (template, kind) in [
        ("-a", K::NegUnary),
        ("+a", K::PosUnary),
        ("not a", K::NotUnary),
        ("not a == b", K::EqualBinary),
    ] {
        assert_eq!(ok(template).kind(), kind, "{template}");
    }
    assert_eq!(ok("-a ** 2").kind(), K::PowerBinary);
    assert_eq!(ok("-a + 2").kind(), K::AddBinary);
}

#[test]
fn binary_operator_kinds() {
    let rows = [
        ("a + b", K::AddBinary),
        ("a - b", K::SubBinary),
        ("a * b", K::MulBinary),
        ("a / b", K::DivBinary),
        ("a // b", K::FloorDivBinary),
        ("a % b", K::ModBinary),
        ("a ** b", K::PowerBinary),
        ("a ~ b", K::ConcatBinary),
        ("a and b", K::AndBinary),
        ("a or b", K::OrBinary),
        ("a xor b", K::XorBinary),
        ("a b-and b", K::BitwiseAndBinary),
        ("a b-or b", K::BitwiseOrBinary),
        ("a b-xor b", K::BitwiseXorBinary),
        ("a in b", K::InBinary),
        ("a not in b", K::NotInBinary),
        ("a == b", K::EqualBinary),
        ("a != b", K::NotEqualBinary),
        ("a < b", K::LessBinary),
        ("a > b", K::GreaterBinary),
        ("a >= b", K::GreaterEqualBinary),
        ("a <= b", K::LessEqualBinary),
        ("a <=> b", K::SpaceshipBinary),
        ("a .. b", K::RangeBinary),
        ("a starts with b", K::StartsWithBinary),
        ("a ends with b", K::EndsWithBinary),
        ("a has some b", K::HasSomeBinary),
        ("a has every b", K::HasEveryBinary),
        ("a matches '/x/'", K::MatchesBinary),
    ];
    for (template, kind) in rows {
        assert_eq!(ok(template).kind(), kind, "{template}");
    }
}
