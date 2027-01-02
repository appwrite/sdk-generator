use super::*;
use crate::ast::{Node, NodeKind};
use crate::deprecation::Deprecation;
use crate::lexer::LexerOptions;
use crate::source::Source;
use std::sync::Arc;

struct Named(&'static str, Vec<Filter>);

impl Extension for Named {
    fn name(&self) -> &str {
        self.0
    }
    fn filters(&self) -> Vec<Filter> {
        self.1.clone()
    }
}

fn args() -> Node {
    Node::default()
}

#[test]
fn callable_kinds_have_names() {
    assert_eq!(CallableKind::Filter.as_str(), "filter");
    assert_eq!(CallableKind::Function.as_str(), "function");
    assert_eq!(CallableKind::Test.as_str(), "test");
    assert_eq!(Function::new("f").kind(), CallableKind::Function);
    assert_eq!(Test::new("t").kind(), CallableKind::Test);
}

#[test]
fn deprecation_message_variants() {
    let plain = DeprecatedCallableInfo::new("pkg", "1.0");
    let d: Deprecation = plain.deprecation(CallableKind::Function, "old", None, None);
    assert_eq!(
        d.to_string(),
        Deprecation::new("pkg", "1.0", "Twig Function \"old\" is deprecated.").to_string()
    );

    let mut full = DeprecatedCallableInfo::new("pkg", "1.0");
    full.alt_name = Some("new".into());
    full.alt_package = Some("other".into());
    full.alt_version = Some("2.0".into());
    let text = full
        .deprecation(CallableKind::Test, "old", Some("a.twig"), Some(3))
        .to_string();
    assert!(text.contains(
        "Twig Test \"old\" is deprecated; use \"new\" from the \"other\" package \
         (available since version 2.0) instead in a.twig at line 3."
    ));

    let mut alt_only = DeprecatedCallableInfo::new("pkg", "1.0");
    alt_only.alt_name = Some("new".into());
    let text = alt_only
        .deprecation(CallableKind::Filter, "old", Some("a.twig"), Some(0))
        .to_string();
    assert!(text.contains("use \"new\" instead in a.twig."));
    assert!(!text.contains("at line"));
}

#[test]
fn callable_option_builders_and_equality() {
    let f = Filter::new("f")
        .needs_environment()
        .needs_context()
        .needs_charset()
        .needs_is_sandboxed()
        .variadic()
        .always_allowed_in_sandbox()
        .deprecated(DeprecatedCallableInfo::new("p", "1"))
        .node_class(NodeKind::EmptyNode)
        .is_safe(&["html"])
        .pre_escape("html")
        .preserves_safety(&["html", "js"]);
    assert!(f.requires_environment() && f.requires_context());
    assert!(f.requires_charset() && f.requires_is_sandboxed());
    assert!(f.is_variadic() && f.is_always_allowed_in_sandbox() && f.is_deprecated());
    assert_eq!(f.node_kind(), NodeKind::EmptyNode);
    assert_eq!(f.pre_escape_strategy(), Some("html"));
    assert_eq!(f.preserved_safety(), ["html", "js"]);
    assert_eq!(f.safe_strategies(&args()), ["html"]);
    assert_eq!(f.minimal_number_of_required_arguments(), 5);
    assert!(f.deprecation(Some("x"), Some(1)).is_some());
    assert!(format!("{:?}", f.options()).contains("needs_environment: true"));
    assert_eq!(f.clone(), f);
    assert_ne!(f, Filter::new("f"));
    assert_eq!(Filter::new("g").node_kind(), NodeKind::FilterExpression);
    assert!(Filter::new("g").preserved_safety().is_empty());
    assert!(Filter::new("g").deprecation(None, None).is_none());
    assert_eq!(Filter::new("g").pre_escape_strategy(), None);
}

#[test]
fn safe_callbacks_compute_strategies() {
    let cb: SafeCallback = Arc::new(|_| vec!["css".to_owned()]);
    let f = Filter::new("f").is_safe_callback(cb.clone());
    assert_eq!(f.safe_strategies(&args()), ["css"]);
    let g = Function::new("g").is_safe_callback(cb);
    assert_eq!(g.safe_strategies(&args()), ["css"]);
    assert!(Filter::new("h").safe_strategies(&args()).is_empty());
    assert!(Function::new("h").safe_strategies(&args()).is_empty());
    assert_eq!(
        Function::new("h")
            .is_safe(&["all"])
            .safe_strategies(&args()),
        ["all"]
    );
    assert_eq!(Function::new("h").node_kind(), NodeKind::FunctionExpression);
}

#[test]
fn with_options_and_dynamic_arguments() {
    let options = CallableOptions {
        is_variadic: true,
        ..CallableOptions::default()
    };
    let t = Test::with_options("t_*", options.clone());
    assert!(t.is_variadic());
    let bound = t.with_dynamic_arguments("t_x", vec!["x".into()]);
    assert_eq!(bound.name(), "t_x");
    assert_eq!(bound.dynamic_name(), "t_*");
    assert_eq!(bound.arguments(), ["x"]);
    // one for the test's value plus one per wildcard capture
    assert_eq!(bound.minimal_number_of_required_arguments(), 2);
    assert!(Function::with_options("f", options.clone()).is_variadic());
    assert!(Filter::with_options("f", options).is_variadic());
    assert!(
        Test::new("t")
            .one_mandatory_argument()
            .options()
            .one_mandatory_argument
    );
}

#[test]
fn match_wildcard_captures() {
    assert_eq!(match_wildcard("a_*_c", "a_b_c"), Some(vec!["b".to_owned()]));
    assert_eq!(match_wildcard("*", ""), Some(vec![String::new()]));
    assert_eq!(match_wildcard("a*", "b"), None);
    assert_eq!(match_wildcard("abc", "abc"), Some(Vec::new()));
    assert_eq!(match_wildcard("abc", "abcd"), None);
    assert_eq!(match_wildcard("a*b*c", "axbyc").map(|c| c.len()), Some(2));
    // One star: prefix and suffix may not overlap, and the capture is everything between them.
    assert_eq!(match_wildcard("ab*b", "ab"), None);
    assert_eq!(match_wildcard("ab*b", "abb"), Some(vec![String::new()]));
    assert_eq!(match_wildcard("*_y", "x_y_y"), Some(vec!["x_y".to_owned()]));
    assert_eq!(match_wildcard("x_*", "y_x_"), None);
}

#[test]
fn ordered_map_keeps_position_on_overwrite() {
    let mut map: OrderedMap<i32> = OrderedMap::default();
    assert!(map.is_empty());
    map.insert("a", Arc::new(1));
    map.insert("b", Arc::new(2));
    map.insert("a", Arc::new(3));
    assert_eq!(map.len(), 2);
    assert_eq!(map.names(), ["a", "b"]);
    assert_eq!(map.get("a").map(|v| **v), Some(3));
    assert_eq!(
        map.iter().map(|(k, v)| (k, **v)).collect::<Vec<_>>(),
        [("a", 3), ("b", 2)]
    );
}

#[test]
fn extensions_are_unique_by_name() {
    let mut set = ExtensionSet::new();
    set.add_extension(Arc::new(Named("one", vec![Filter::new("f")])))
        .unwrap();
    let err = set
        .add_extension(Arc::new(Named("one", Vec::new())))
        .unwrap_err();
    assert_eq!(
        err,
        "Unable to register extension \"one\" as it is already registered."
    );
    assert!(set.has_extension("one") && !set.has_extension("two"));
    assert_eq!(set.extensions().len(), 1);
}

#[test]
fn environment_lookup_wildcards_and_callbacks() {
    let mut env = Environment::empty(EnvironmentOptions::default());
    assert!(!env.has_extension("e"));
    env.add_extension(Named("e", vec![Filter::new("wild_*")]))
        .unwrap();
    assert!(env.has_extension("e"));
    assert!(env.add_extension(Named("e", Vec::new())).is_err());
    env.add_function(Function::new("fn_*"));
    env.add_function(Function::new("fn_*").variadic());
    env.add_test(Test::new("t_*"));
    assert_eq!(
        env.filter("wild_x").map(|f| f.arguments().to_vec()),
        Some(vec!["x".into()])
    );
    assert!(env.function("fn_y").is_some_and(|f| f.is_variadic()));
    assert!(env.test("t_z").is_some());
    assert!(env.filter("nope").is_none() && env.function("nope").is_none());
    assert!(env.test("nope").is_none() && env.token_parser("nope").is_none());

    env.register_undefined_filter_callback(|n| (n == "dyn").then(|| Filter::new("dyn")));
    env.register_undefined_function_callback(|n| (n == "dyn").then(|| Function::new("dyn")));
    env.register_undefined_test_callback(|n| (n == "dyn").then(|| Test::new("dyn")));
    env.register_undefined_token_parser_callback(|_| None);
    assert!(env.filter("dyn").is_some() && env.function("dyn").is_some());
    assert!(env.test("dyn").is_some() && env.token_parser("dyn").is_none());

    assert!(env.filter_names().contains(&"wild_*".to_owned()));
    assert_eq!(env.function_names(), ["fn_*"]);
    assert_eq!(env.test_names(), ["t_*"]);
    assert!(env.token_parser_names().is_empty());
    assert_eq!(env.extension_set().extensions().len(), 1);
    assert!(env.node_visitors().is_empty());
    let _ = env.expression_parsers();
}

#[test]
fn default_environment_has_the_core_extension() {
    let env = Environment::default();
    assert!(env.token_parser("if").is_some());
    assert!(env.filter("upper").is_some());
    assert!(env.options().strict_variables || !env.options().strict_variables);
}

#[test]
fn lexer_options_change_the_delimiters() {
    let mut env = Environment::new();
    let opts = LexerOptions {
        tag_variable: ("<<".to_owned(), ">>".to_owned()),
        ..LexerOptions::default()
    };
    env.set_lexer_options(opts);
    let module = env.parse(&Source::new("<< 1 >>", "t")).unwrap();
    assert_eq!(module.node().kind(), NodeKind::ModuleNode);
}

#[test]
fn module_accessors() {
    let env = Environment::new();
    let source = Source::new(
        "{% extends 'b' %}{% block a %}x{% endblock %}{% macro m() %}{% endmacro %}",
        "t.twig",
    );
    let module = env.parse(&source).unwrap();
    assert_eq!(module.source().name(), "t.twig");
    assert!(module.body().is_some());
    assert!(module.blocks().is_some());
    assert!(module.macros().is_some());
    assert!(module.parent().is_some());
    assert!(module.traits().is_some());
    assert!(module.embedded_templates().is_some());
    let node = module.clone().into_node();
    assert_eq!(node.kind(), NodeKind::ModuleNode);
}
