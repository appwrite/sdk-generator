//! `Twig\Extension\EscaperExtension`: the `autoescape` tag and the escaping filters.

use crate::ast::{Node, NodeKind};
use crate::env::{Autoescape, Extension, Filter, SafeCallback};
use crate::parser::tags::{AutoEscapeTokenParser, TokenParser};
use std::sync::Arc;

/// `Twig\Extension\EscaperExtension`: the `escape`/`e`/`raw`/`force_escape` filters and the `autoescape` tag.
pub struct EscaperExtension {
    default_strategy: Autoescape,
}

impl EscaperExtension {
    /// An extension with `default_strategy` as the automatic escaping mode.
    pub fn new(default_strategy: Autoescape) -> Self {
        Self { default_strategy }
    }

    /// The automatic escaping mode.
    pub fn default_strategy(&self) -> &Autoescape {
        &self.default_strategy
    }
}

impl Extension for EscaperExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\EscaperExtension"
    }

    fn token_parsers(&self) -> Vec<Arc<dyn TokenParser>> {
        vec![Arc::new(AutoEscapeTokenParser)]
    }

    fn filters(&self) -> Vec<Filter> {
        let callback: SafeCallback = Arc::new(escape_filter_is_safe);
        vec![
            Filter::new("escape")
                .is_safe_callback(callback.clone())
                .node_class(NodeKind::EscapeFilter),
            Filter::new("e")
                .is_safe_callback(callback)
                .node_class(NodeKind::EscapeFilter),
            Filter::new("raw")
                .is_safe(&["all"])
                .node_class(NodeKind::RawFilter),
        ]
    }
}

/// `EscaperExtension::escapeFilterIsSafe()`: a constant strategy argument is
/// the safe strategy, a dynamic one is unknown, no argument means `html`.
fn escape_filter_is_safe(args: &Node) -> Vec<String> {
    match args.children().first() {
        None => vec!["html".to_owned()],
        Some((_, arg)) if arg.kind() == NodeKind::ConstantExpression => arg
            .attr("value")
            .and_then(|v| v.as_str())
            .map(|s| vec![s.to_owned()])
            .unwrap_or_default(),
        Some(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Attr, Node};

    fn constant(value: Attr) -> Node {
        let mut n = Node::new(NodeKind::ConstantExpression, Vec::new(), Vec::new(), 1);
        n.set_attr("value", value);
        n
    }

    fn args(children: Vec<Node>) -> Node {
        Node::with_list(NodeKind::Nodes, children, 1)
    }

    #[test]
    fn registers_escape_aliases_and_raw() {
        let ext = EscaperExtension::new(Autoescape::Off);
        let filters = ext.filters();
        let names: Vec<&str> = filters.iter().map(|f| f.name()).collect();
        assert_eq!(names, ["escape", "e", "raw"]);
        assert_eq!(filters[0].node_kind(), NodeKind::EscapeFilter);
        assert_eq!(filters[1].node_kind(), NodeKind::EscapeFilter);
        assert_eq!(filters[2].node_kind(), NodeKind::RawFilter);
        assert_eq!(
            filters[2].options().is_safe.as_deref(),
            Some(&["all".to_owned()][..])
        );
        assert_eq!(ext.default_strategy(), &Autoescape::Off);
        assert_eq!(ext.token_parsers().len(), 1);
    }

    #[test]
    fn escape_safety_depends_on_the_argument() {
        let escape = &EscaperExtension::new(Autoescape::Off).filters()[0];
        assert_eq!(escape.safe_strategies(&args(vec![])), ["html"]);
        let js = args(vec![constant(Attr::Str("js".into()))]);
        assert_eq!(escape.safe_strategies(&js), ["js"]);
        let non_string = args(vec![constant(Attr::Int(1))]);
        assert!(escape.safe_strategies(&non_string).is_empty());
        let dynamic = args(vec![Node::new(
            NodeKind::ContextVariable,
            Vec::new(),
            Vec::new(),
            1,
        )]);
        assert!(escape.safe_strategies(&dynamic).is_empty());
    }
}
