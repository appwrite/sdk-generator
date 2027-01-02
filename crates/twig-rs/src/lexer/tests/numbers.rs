use super::*;

fn number(code: &str) -> TokenValue {
    let s = lex(code);
    s.tokens()
        .iter()
        .find(|t| t.token_type() == TokenType::Number)
        .unwrap()
        .value()
        .clone()
}

#[test]
fn integers_and_underscores() {
    assert_eq!(number("{{ 1 }}"), TokenValue::Int(1));
    assert_eq!(number("{{ 1_000 }}"), TokenValue::Int(1000));
    assert_eq!(number("{{ 1_2_3 }}"), TokenValue::Int(123));
    assert_eq!(number("{{ 007 }}"), TokenValue::Int(7));
    assert_eq!(
        number("{{ 9223372036854775807 }}"),
        TokenValue::Int(i64::MAX)
    );
}

#[test]
fn integer_overflow_becomes_float() {
    assert_eq!(
        number("{{ 9223372036854775808 }}"),
        TokenValue::Float(9_223_372_036_854_775_808.0)
    );
    let v = number("{{ 922337203685477580700 }}");
    assert_eq!(v, TokenValue::Float(9.223372036854776e20));
    assert_eq!(v.to_php_string(), "9.2233720368548E+20");
}

#[test]
fn fractions_and_exponents_are_floats() {
    assert_eq!(number("{{ 1.5 }}"), TokenValue::Float(1.5));
    assert_eq!(number("{{ 1_000.5_5 }}"), TokenValue::Float(1000.55));
    assert_eq!(number("{{ 1e3 }}"), TokenValue::Float(1000.0));
    assert_eq!(number("{{ 1E-3 }}"), TokenValue::Float(0.001));
    assert_eq!(number("{{ 1.5e+3 }}"), TokenValue::Float(1500.0));
    assert_eq!(number("{{ 1_0.5e2 }}"), TokenValue::Float(1050.0));
    assert_eq!(number("{{ 1e400 }}"), TokenValue::Float(f64::INFINITY));
}

#[test]
fn malformed_numbers_split_like_php() {
    // "1." is the number 1 followed by the "." operator
    assert_eq!(
        repr("{{ 1. }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NUMBER_TYPE(1)",
            "OPERATOR_TYPE(.)",
            "VAR_END_TYPE()"
        ])
    );
    // a lone underscore is not part of the number: 1 then name "_"
    assert_eq!(
        repr("{{ 1_ }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NUMBER_TYPE(1)",
            "NAME_TYPE(_)",
            "VAR_END_TYPE()"
        ])
    );
    assert_eq!(
        repr("{{ 1__2 }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NUMBER_TYPE(1)",
            "NAME_TYPE(__2)",
            "VAR_END_TYPE()"
        ])
    );
    assert_eq!(
        repr("{{ 1e }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NUMBER_TYPE(1)",
            "NAME_TYPE(e)",
            "VAR_END_TYPE()"
        ])
    );
    assert_eq!(
        repr("{{ 1..2 }}"),
        strings(&[
            "VAR_START_TYPE()",
            "NUMBER_TYPE(1)",
            "OPERATOR_TYPE(..)",
            "NUMBER_TYPE(2)",
            "VAR_END_TYPE()"
        ])
    );
    // a leading dot is an operator, not a fraction
    assert_eq!(
        repr("{{ .5 }}"),
        strings(&[
            "VAR_START_TYPE()",
            "OPERATOR_TYPE(.)",
            "NUMBER_TYPE(5)",
            "VAR_END_TYPE()"
        ])
    );
}

#[test]
fn php_float_formatting() {
    use crate::token::php_float_to_string as f;
    assert_eq!(f(1050.0), "1050");
    assert_eq!(f(0.1), "0.1");
    assert_eq!(f(-1.5), "-1.5");
    assert_eq!(f(1e20), "1.0E+20");
    assert_eq!(f(1e14), "1.0E+14");
    assert_eq!(f(123456789012.0), "123456789012");
    assert_eq!(f(0.0001), "0.0001");
    assert_eq!(f(0.00001), "1.0E-5");
    assert_eq!(f(1.5e-7), "1.5E-7");
    assert_eq!(f(0.0), "0");
    assert_eq!(f(-0.0), "-0");
    assert_eq!(f(f64::INFINITY), "INF");
    assert_eq!(f(f64::NEG_INFINITY), "-INF");
    assert_eq!(f(f64::NAN), "NAN");
    assert_eq!(f(123456789012345.0), "1.2345678901234E+14");
    assert_eq!(f(0.1 + 0.2), "0.3");
}
