//! Test metadata of `CoreExtension::getTests()`.

use crate::ast::NodeKind;
use crate::env::Test;

/// A sandbox-safe test implemented by a dedicated node class.
fn node(name: &str, kind: NodeKind) -> Test {
    Test::new(name).node_class(kind).always_allowed_in_sandbox()
}

pub(super) fn tests() -> Vec<Test> {
    vec![
        node("even", NodeKind::EvenTest),
        node("odd", NodeKind::OddTest),
        node("defined", NodeKind::DefinedTest),
        node("same as", NodeKind::SameasTest).one_mandatory_argument(),
        node("none", NodeKind::NullTest),
        node("null", NodeKind::NullTest),
        node("divisible by", NodeKind::DivisiblebyTest).one_mandatory_argument(),
        Test::new("constant").node_class(NodeKind::ConstantTest),
        Test::new("empty").always_allowed_in_sandbox(),
        node("iterable", NodeKind::NonStringCoercingInputTest),
        node("sequence", NodeKind::NonStringCoercingInputTest),
        node("mapping", NodeKind::NonStringCoercingInputTest),
        node("true", NodeKind::SameAsTrueTest),
        node("false", NodeKind::SameAsFalseTest),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(all: &'a [Test], name: &str) -> &'a Test {
        all.iter().find(|t| t.name() == name).expect("test exists")
    }

    #[test]
    fn registers_every_core_test_in_order() {
        let names: Vec<String> = tests().iter().map(|t| t.name().to_owned()).collect();
        assert_eq!(
            names,
            [
                "even",
                "odd",
                "defined",
                "same as",
                "none",
                "null",
                "divisible by",
                "constant",
                "empty",
                "iterable",
                "sequence",
                "mapping",
                "true",
                "false"
            ]
        );
    }

    #[test]
    fn node_classes() {
        let all = tests();
        assert_eq!(find(&all, "even").node_kind(), NodeKind::EvenTest);
        assert_eq!(find(&all, "none").node_kind(), NodeKind::NullTest);
        assert_eq!(find(&all, "null").node_kind(), NodeKind::NullTest);
        assert_eq!(find(&all, "same as").node_kind(), NodeKind::SameasTest);
        assert_eq!(
            find(&all, "divisible by").node_kind(),
            NodeKind::DivisiblebyTest
        );
        assert_eq!(find(&all, "constant").node_kind(), NodeKind::ConstantTest);
        assert_eq!(find(&all, "true").node_kind(), NodeKind::SameAsTrueTest);
        assert_eq!(find(&all, "false").node_kind(), NodeKind::SameAsFalseTest);
        assert_eq!(find(&all, "empty").node_kind(), NodeKind::TestExpression);
        for name in ["iterable", "sequence", "mapping"] {
            assert_eq!(
                find(&all, name).node_kind(),
                NodeKind::NonStringCoercingInputTest
            );
        }
    }

    #[test]
    fn one_mandatory_argument_only_where_declared() {
        let all = tests();
        let with: Vec<&str> = all
            .iter()
            .filter(|t| t.has_one_mandatory_argument())
            .map(|t| t.name())
            .collect();
        assert_eq!(with, ["same as", "divisible by"]);
    }

    #[test]
    fn sandbox_allowance() {
        let all = tests();
        for t in &all {
            assert_eq!(
                t.is_always_allowed_in_sandbox(),
                t.name() != "constant",
                "{}",
                t.name()
            );
        }
    }
}
