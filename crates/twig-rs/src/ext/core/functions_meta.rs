//! Function metadata of `CoreExtension::getFunctions()`.

use super::function_parsers::{attribute_function, block_function, parent_function};
use crate::ast::NodeKind;
use crate::env::Function;

pub(super) fn functions() -> Vec<Function> {
    vec![
        parent_function(),
        block_function(),
        attribute_function(),
        Function::new("max"),
        Function::new("min"),
        Function::new("range"),
        Function::new("constant"),
        Function::new("cycle"),
        Function::new("random").needs_charset(),
        Function::new("date"),
        Function::new("include")
            .needs_environment()
            .needs_context()
            .is_safe(&["all"]),
        Function::new("include_only")
            .needs_environment()
            .is_safe(&["all"]),
        Function::new("source")
            .needs_environment()
            .is_safe(&["all"]),
        Function::new("enum_cases").node_class(NodeKind::EnumCasesFunction),
        Function::new("enum").node_class(NodeKind::EnumFunction),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(all: &'a [Function], name: &str) -> &'a Function {
        all.iter()
            .find(|f| f.name() == name)
            .expect("function exists")
    }

    #[test]
    fn registers_every_core_function_in_order() {
        let names: Vec<String> = functions().iter().map(|f| f.name().to_owned()).collect();
        assert_eq!(
            names,
            [
                "parent",
                "block",
                "attribute",
                "max",
                "min",
                "range",
                "constant",
                "cycle",
                "random",
                "date",
                "include",
                "include_only",
                "source",
                "enum_cases",
                "enum"
            ]
        );
    }

    #[test]
    fn parsing_functions_have_a_parser_callable() {
        let all = functions();
        for name in ["parent", "block", "attribute"] {
            assert!(
                find(&all, name).options().parser_callable.is_some(),
                "{name}"
            );
        }
        assert!(find(&all, "max").options().parser_callable.is_none());
    }

    #[test]
    fn include_family_options() {
        let all = functions();
        let include = find(&all, "include");
        assert!(include.requires_environment() && include.requires_context());
        assert_eq!(
            include.options().is_safe.as_deref(),
            Some(&["all".to_owned()][..])
        );
        let only = find(&all, "include_only");
        assert!(only.requires_environment() && !only.requires_context());
        assert!(find(&all, "source").requires_environment());
        assert!(find(&all, "random").requires_charset());
    }

    #[test]
    fn enum_functions_use_their_node_classes() {
        let all = functions();
        assert_eq!(find(&all, "enum").node_kind(), NodeKind::EnumFunction);
        assert_eq!(
            find(&all, "enum_cases").node_kind(),
            NodeKind::EnumCasesFunction
        );
        assert_eq!(find(&all, "min").node_kind(), NodeKind::FunctionExpression);
    }
}
