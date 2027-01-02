//! Node traversal (`NodeTraverser` and `NodeVisitorInterface`).

use super::node::Node;
use crate::deprecation::Deprecation;
use crate::env::Environment;
use crate::error::Error;
use crate::source::Source;
use std::cell::RefCell;

/// What a visitor can see besides the node.
pub struct VisitContext<'a> {
    /// The environment the traversal runs for.
    pub env: &'a Environment,
    /// The source of the module being traversed (nodes carry no source of their own).
    pub source: &'a Source,
    /// Deprecations reported while traversing.
    pub deprecations: &'a RefCell<Vec<Deprecation>>,
}

impl VisitContext<'_> {
    /// Records a deprecation notice.
    pub fn deprecate(&self, deprecation: Deprecation) {
        self.deprecations.borrow_mut().push(deprecation);
    }

    /// A syntax error located at `line` of the traversed template.
    pub fn syntax_error(&self, message: impl Into<String>, line: usize) -> Error {
        Error::syntax(message).at_line(line).in_source(self.source)
    }
}

/// `Twig\NodeVisitor\NodeVisitorInterface`.
pub trait NodeVisitor: Send {
    /// Called before the children are visited; may replace the node.
    fn enter_node(&mut self, node: Node, ctx: &VisitContext<'_>) -> Result<Node, Error>;

    /// Called after the children were visited; `None` removes the node.
    fn leave_node(&mut self, node: Node, ctx: &VisitContext<'_>) -> Result<Option<Node>, Error>;

    /// Visitors run in ascending priority order.
    fn priority(&self) -> i32;
}

/// Applies visitors to a tree, lowest priority first.
pub struct NodeTraverser {
    visitors: Vec<Box<dyn NodeVisitor>>,
}

impl NodeTraverser {
    /// A traverser running `visitors` in priority order.
    pub fn new(visitors: Vec<Box<dyn NodeVisitor>>) -> Self {
        let mut traverser = Self {
            visitors: Vec::new(),
        };
        for visitor in visitors {
            traverser.add_visitor(visitor);
        }
        traverser
    }

    /// Adds a visitor, keeping insertion order among equal priorities.
    pub fn add_visitor(&mut self, visitor: Box<dyn NodeVisitor>) {
        let at = self
            .visitors
            .partition_point(|v| v.priority() <= visitor.priority());
        self.visitors.insert(at, visitor);
    }

    /// Visits `node` and its descendants and returns the rewritten tree.
    pub fn traverse(&mut self, node: Node, ctx: &VisitContext<'_>) -> Result<Node, Error> {
        let mut node = node;
        for visitor in &mut self.visitors {
            node = Self::traverse_for_visitor(visitor.as_mut(), node, ctx)?.unwrap_or_default();
        }
        Ok(node)
    }

    fn traverse_for_visitor(
        visitor: &mut dyn NodeVisitor,
        node: Node,
        ctx: &VisitContext<'_>,
    ) -> Result<Option<Node>, Error> {
        let mut node = visitor.enter_node(node, ctx)?;
        let children = std::mem::take(node.children_mut());
        let mut kept = Vec::with_capacity(children.len());
        for (key, child) in children {
            if let Some(replacement) = Self::traverse_for_visitor(visitor, child, ctx)? {
                kept.push((key, replacement));
            }
        }
        *node.children_mut() = kept;
        visitor.leave_node(node, ctx)
    }
}
