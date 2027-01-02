//! Port of `EscaperNodeVisitor` and `SafeAnalysisNodeVisitor`: inserts the
//! `escape` filter into print nodes that are not statically safe.

use crate::ast::calls::filter_expression;
use crate::ast::expr::{constant, constant_null, nodes};
use crate::ast::{Attr, Node, NodeKind as K};
use crate::env::{Autoescape, Environment};
use std::collections::HashMap;

type Status = Option<String>;

fn intersect(a: &[String], b: &[String]) -> Vec<String> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    if a.iter().any(|s| s == "all") {
        return b.to_vec();
    }
    if b.iter().any(|s| s == "all") {
        return a.to_vec();
    }
    a.iter().filter(|s| b.contains(s)).cloned().collect()
}

fn is_operator_escape(kind: K) -> bool {
    matches!(
        kind,
        K::ConditionalTernary | K::ElvisBinary | K::NullCoalesceBinary
    )
}

/// `SafeAnalysisNodeVisitor::getSafe()` computed bottom-up.
pub(crate) fn safe_strategies(node: &Node) -> Vec<String> {
    let mut safe = raw_safe(node);
    if safe.iter().any(|s| s == "html_attr") {
        safe.push("html".into());
        safe.push("html_attr_relaxed".into());
    }
    if safe.iter().any(|s| s == "html_attr_relaxed") {
        safe.push("html".into());
    }
    safe
}

fn raw_safe(node: &Node) -> Vec<String> {
    let kind = node.kind();
    if matches!(
        kind,
        K::ConstantExpression
            | K::BlockReferenceExpression
            | K::ParentExpression
            | K::MacroReferenceExpression
    ) {
        return vec!["all".into()];
    }
    if is_operator_escape(kind) {
        let (Some(l), Some(r)) = (node.node("left"), node.node("right")) else {
            return Vec::new();
        };
        return intersect(&safe_strategies(l), &safe_strategies(r));
    }
    if kind.is_filter() {
        if let Some(Attr::Filter(f)) = node.attr("twig_callable") {
            let empty = Node::default();
            let safe = f.safe_strategies(node.node("arguments").unwrap_or(&empty));
            if !safe.is_empty() {
                return safe;
            }
            let inner = node.node("node").map(safe_strategies).unwrap_or_default();
            return intersect(&inner, f.preserved_safety());
        }
        return Vec::new();
    }
    if kind.is_function()
        && let Some(Attr::Function(f)) = node.attr("twig_callable")
    {
        let empty = Node::default();
        return f.safe_strategies(node.node("arguments").unwrap_or(&empty));
    }
    Vec::new()
}

fn is_safe_for(strategy: &str, expr: &Node) -> bool {
    let safe = safe_strategies(expr);
    safe.iter().any(|s| s == strategy || s == "all")
}

/// The strategy an `autoescape` value stands for. PHP coerces a non-string value into the
/// `string $type` parameters.
fn status_of(value: &Attr) -> Status {
    match value {
        Attr::Str(s) => Some(s.clone()),
        Attr::Bool(true) => Some("1".to_owned()),
        Attr::Int(i) => Some(i.to_string()),
        _ => None,
    }
}

struct Escaper<'a> {
    env: &'a Environment,
    status: Vec<Status>,
    blocks: HashMap<String, Status>,
    default: Status,
}

impl Escaper<'_> {
    fn need_escaping(&self) -> Status {
        match self.status.last() {
            Some(s) => s.clone(),
            None => self.default.clone(),
        }
    }

    /// The strategy of the `autoescape` tag around a block or macro declaration, else the
    /// current one.
    fn declared_or_current(&self, node: &Node) -> Status {
        match node.attr("autoescape") {
            Some(value) => status_of(value),
            None => self.need_escaping(),
        }
    }

    fn escaper_filter(&self, strategy: &str, node: Node) -> Node {
        let line = node.line();
        let Some(filter) = self.env.filter("escape") else {
            return node;
        };
        let args = nodes(
            vec![
                constant(strategy, line),
                constant_null(line),
                constant(true, line),
            ],
            0,
        );
        match filter_expression(filter.node_kind(), node.clone(), filter, args, line) {
            Ok(mut f) => {
                f.set_attr("template_escaper", true);
                f
            }
            Err(_) => node,
        }
    }

    fn escape_expression(&self, expr: Node, strategy: &str) -> Node {
        if is_safe_for(strategy, &expr) {
            expr
        } else {
            self.escaper_filter(strategy, expr)
        }
    }

    fn escape_conditional(&self, mut expr: Node, strategy: &str) -> Node {
        for name in ["left", "right"] {
            if let Some(operand) = expr.remove_node(name) {
                let new = if is_operator_escape(operand.kind()) {
                    self.escape_conditional(operand, strategy)
                } else {
                    self.escape_expression(operand, strategy)
                };
                expr.set_node(name, new);
            }
        }
        expr
    }

    fn pre_escape(&self, mut filter: Node) -> Node {
        let Some(Attr::Filter(f)) = filter.attr("twig_callable") else {
            return filter;
        };
        let Some(strategy) = f.pre_escape_strategy().map(str::to_owned) else {
            return filter;
        };
        if let Some(inner) = filter.remove_node("node") {
            let new = if is_safe_for(&strategy, &inner) {
                inner
            } else {
                self.escaper_filter(&strategy, inner)
            };
            filter.set_node("node", new);
        }
        filter
    }

    fn walk(&mut self, mut node: Node) -> Node {
        let kind = node.kind();
        match kind {
            K::AutoEscapeNode => {
                self.status.push(node.attr("value").and_then(status_of));
            }
            K::BlockNode => {
                let name = node.name_attr().unwrap_or_default();
                let s = self
                    .blocks
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| self.declared_or_current(&node));
                self.status.push(s);
            }
            K::MacroNode => {
                let s = self.declared_or_current(&node);
                self.status.push(s);
            }
            _ => {}
        }
        let children = std::mem::take(node.children_mut());
        let children: Vec<(String, Node)> = children
            .into_iter()
            .map(|(k, c)| (k, self.walk(c)))
            .collect();
        *node.children_mut() = children;

        if kind.is_filter() {
            return self.pre_escape(node);
        }
        if kind == K::PrintNode
            && let Some(strategy) = self.need_escaping()
        {
            if let Some(expr) = node.remove_node("expr") {
                let new = if is_operator_escape(expr.kind()) {
                    self.escape_conditional(expr, &strategy)
                } else {
                    self.escape_expression(expr, &strategy)
                };
                node.set_node("expr", new);
            }
            return node;
        }
        match kind {
            K::AutoEscapeNode | K::BlockNode | K::MacroNode => {
                self.status.pop();
            }
            K::BlockReferenceNode => {
                let name = node.name_attr().unwrap_or_default().to_owned();
                let s = self.need_escaping();
                self.blocks.insert(name, s);
            }
            _ => {}
        }
        node
    }
}

/// Applies the escaper to a `ModuleNode`.
pub(crate) fn apply(env: &Environment, module: Node, template_name: &str) -> Node {
    let default = match &env.options().autoescape {
        Autoescape::Off => None,
        Autoescape::Strategy(s) => Some(s.clone()),
        Autoescape::Name => crate::escaper::guess_strategy(template_name),
        Autoescape::Callback(f) => f.call(template_name),
    };
    // An embedded template declared inside an `autoescape` tag starts with its strategy.
    let status = module
        .attr("autoescape")
        .map(status_of)
        .into_iter()
        .collect();
    let mut esc = Escaper {
        env,
        status,
        blocks: HashMap::new(),
        default: default.clone(),
    };
    let mut node = esc.walk(module);
    node.set_attr("strategy", default.map_or(Attr::Bool(false), Attr::Str));
    node
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    fn render_ast(code: &str, autoescape: Autoescape) -> String {
        let env = Environment::with_options(crate::env::EnvironmentOptions {
            autoescape,
            ..Default::default()
        });
        let m = env
            .parse(&Source::new(code, "a.twig"))
            .map(|m| m.into_node());
        match m {
            Ok(n) => crate::ast::dump::dump(&apply(&env, n, "a.twig")),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn escapes_unsafe_prints_only() {
        let d = render_ast(
            "{{ a }}{{ 'x' }}{{ a|raw }}{{ a|e }}",
            Autoescape::Strategy("html".into()),
        );
        assert_eq!(d.matches("EscapeFilter").count(), 2, "{d}");
        assert!(!render_ast("{{ a }}", Autoescape::Off).contains("EscapeFilter"));
    }

    #[test]
    fn conditional_operands_and_blocks() {
        let d = render_ast("{{ a ? b : 'x' }}", Autoescape::Strategy("html".into()));
        assert_eq!(d.matches("EscapeFilter").count(), 1, "{d}");
        let d = render_ast(
            "{% autoescape false %}{{ a }}{% endautoescape %}{{ a|upper }}{{ a|nl2br }}",
            Autoescape::Strategy("html".into()),
        );
        assert!(d.matches("EscapeFilter").count() >= 2, "{d}");
        let d = render_ast("{% block b %}{{ a }}{% endblock %}", Autoescape::Name);
        assert!(d.contains("EscapeFilter"), "{d}");
    }
}
