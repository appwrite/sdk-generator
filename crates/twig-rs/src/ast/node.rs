//! The generic AST node (`Twig\Node\Node`).

use super::kind::NodeKind;
use crate::env::{Filter, Function, Test};
use std::sync::Arc;

/// The line PHP uses (`-1`) for synthetic nodes without a source position.
pub const LINE_UNKNOWN: usize = usize::MAX;

/// A node attribute value (the PHP `mixed` of `Node::getAttribute()`).
#[derive(Debug, Clone, PartialEq)]
pub enum Attr {
    /// A PHP `null`.
    Null,
    /// A boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A float.
    Float(f64),
    /// A string.
    Str(String),
    /// A node stored as an attribute (e.g. `embedded_templates`).
    Node(Box<Node>),
    /// A PHP list.
    List(Vec<Attr>),
    /// A PHP associative array, in insertion order.
    Map(Vec<(String, Attr)>),
    /// The resolved filter of a filter expression.
    Filter(Arc<Filter>),
    /// The resolved function of a function expression.
    Function(Arc<Function>),
    /// The resolved test of a test expression.
    Test(Arc<Test>),
}

impl Attr {
    /// The boolean, if this is one.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Attr::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// The string, if this is one.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Attr::Str(s) => Some(s),
            _ => None,
        }
    }

    /// The integer, if this is one.
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Attr::Int(i) => Some(*i),
            _ => None,
        }
    }

    /// The node, if this holds one.
    pub fn as_node(&self) -> Option<&Node> {
        match self {
            Attr::Node(n) => Some(n),
            _ => None,
        }
    }

    /// Whether this is `null`.
    pub fn is_null(&self) -> bool {
        matches!(self, Attr::Null)
    }
}

impl From<bool> for Attr {
    fn from(v: bool) -> Self {
        Attr::Bool(v)
    }
}

impl From<i64> for Attr {
    fn from(v: i64) -> Self {
        Attr::Int(v)
    }
}

impl From<&str> for Attr {
    fn from(v: &str) -> Self {
        Attr::Str(v.to_owned())
    }
}

impl From<String> for Attr {
    fn from(v: String) -> Self {
        Attr::Str(v)
    }
}

/// A node of the template tree.
///
/// Children are named (`"body"`, `"expr"`, ...) or numbered (`"0"`, `"1"`, ...)
/// exactly as in PHP, and keep their insertion order.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    kind: NodeKind,
    nodes: Vec<(String, Node)>,
    attributes: Vec<(String, Attr)>,
    line: usize,
    tag: Option<String>,
    documentation: Option<String>,
    cache: NodeCache,
}

/// A lazily computed, typed value attached to a node (e.g. a resolved callable).
/// Ignored by `Clone`, `PartialEq` and `Debug`; dropped by every mutating accessor.
#[derive(Default)]
pub struct NodeCache(std::sync::OnceLock<Box<dyn CacheAny>>);

/// What a [`NodeCache`] can hold: any type that is `Send + Sync` (off single-threaded wasm).
pub trait CacheAny: std::any::Any + crate::sync::MaybeSendSync {}

impl<T: std::any::Any + crate::sync::MaybeSendSync> CacheAny for T {}

impl NodeCache {
    /// The cached `T`, computing it with `init` on first use; `None` if another type is cached.
    pub fn get_or_init<T: std::any::Any + crate::sync::MaybeSendSync>(
        &self,
        init: impl FnOnce() -> T,
    ) -> Option<&T> {
        let held: &dyn CacheAny = &**self.0.get_or_init(|| Box::new(init()));
        (held as &dyn std::any::Any).downcast_ref::<T>()
    }

    fn clear(&mut self) {
        self.0 = std::sync::OnceLock::new();
    }
}

impl Clone for NodeCache {
    fn clone(&self) -> Self {
        NodeCache::default()
    }
}

impl PartialEq for NodeCache {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for NodeCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NodeCache")
    }
}

impl Default for Node {
    /// An `EmptyNode` on line 0.
    fn default() -> Self {
        Node::new(NodeKind::EmptyNode, Vec::new(), Vec::new(), 0)
    }
}

impl Node {
    /// A node of `kind` with named children, attributes and a line number.
    pub fn new(
        kind: NodeKind,
        nodes: Vec<(String, Node)>,
        attributes: Vec<(String, Attr)>,
        line: usize,
    ) -> Self {
        Node {
            kind,
            nodes,
            attributes,
            line,
            tag: None,
            documentation: None,
            cache: NodeCache::default(),
        }
    }

    /// A node whose children are numbered `0..n`.
    pub fn with_list(kind: NodeKind, children: Vec<Node>, line: usize) -> Self {
        let nodes = children
            .into_iter()
            .enumerate()
            .map(|(i, n)| (i.to_string(), n))
            .collect();
        Node::new(kind, nodes, Vec::new(), line)
    }

    /// The lazily computed interpreter data of this node (see [`NodeCache`]).
    pub fn cache(&self) -> &NodeCache {
        &self.cache
    }

    /// The PHP node class this node stands for.
    pub fn kind(&self) -> NodeKind {
        self.kind
    }

    /// `Node::getTemplateLine()`.
    pub fn line(&self) -> usize {
        self.line
    }

    /// Sets the template line (`setSourceContext`/`getTemplateLine()` counterpart).
    pub fn set_line(&mut self, line: usize) {
        self.cache.clear();
        self.line = line;
    }

    /// `Node::getNodeTag()`: the tag that produced the node, if any.
    pub fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    /// Records the tag that produced the node (`getNodeTag()`).
    pub fn set_tag(&mut self, tag: impl Into<String>) {
        self.cache.clear();
        self.tag = Some(tag.into());
    }

    /// The doc comment (`{#* ... #}`) attached to the node.
    pub fn documentation(&self) -> Option<&str> {
        self.documentation.as_deref()
    }

    /// Attaches or clears the doc comment.
    pub fn set_documentation(&mut self, documentation: Option<String>) {
        self.cache.clear();
        self.documentation = documentation;
    }

    /// Whether a child named `name` exists.
    pub fn has_node(&self, name: &str) -> bool {
        self.nodes.iter().any(|(k, _)| k == name)
    }

    /// The child named `name`.
    pub fn node(&self, name: &str) -> Option<&Node> {
        self.nodes.iter().find(|(k, _)| k == name).map(|(_, n)| n)
    }

    /// The child named `name`, mutably.
    pub fn node_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.cache.clear();
        self.nodes
            .iter_mut()
            .find(|(k, _)| k == name)
            .map(|(_, n)| n)
    }

    /// `Node::setNode()`: replaces the child in place or appends it.
    pub fn set_node(&mut self, name: impl Into<String>, node: Node) {
        self.cache.clear();
        let name = name.into();
        match self.nodes.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = node,
            None => self.nodes.push((name, node)),
        }
    }

    /// Removes and returns the child named `name`.
    pub fn remove_node(&mut self, name: &str) -> Option<Node> {
        self.cache.clear();
        let at = self.nodes.iter().position(|(k, _)| k == name)?;
        Some(self.nodes.remove(at).1)
    }

    /// Appends a child under the next free numeric key (PHP `$nodes[] = ...`).
    pub fn push_node(&mut self, node: Node) {
        self.cache.clear();
        let next = self
            .nodes
            .iter()
            .filter_map(|(k, _)| k.parse::<usize>().ok())
            .max()
            .map_or(0, |m| m + 1);
        self.nodes.push((next.to_string(), node));
    }

    /// `count($node)`.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the node has no children.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// The `(name, child)` pairs in order.
    pub fn children(&self) -> &[(String, Node)] {
        &self.nodes
    }

    /// The `(name, child)` pairs, mutably.
    pub fn children_mut(&mut self) -> &mut Vec<(String, Node)> {
        self.cache.clear();
        &mut self.nodes
    }

    /// The children, consuming the node.
    pub fn into_children(self) -> Vec<(String, Node)> {
        self.nodes
    }

    /// Whether the attribute exists.
    pub fn has_attr(&self, name: &str) -> bool {
        self.attributes.iter().any(|(k, _)| k == name)
    }

    /// The attribute `name`.
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// The attribute `name`, mutably.
    pub fn attr_mut(&mut self, name: &str) -> Option<&mut Attr> {
        self.cache.clear();
        self.attributes
            .iter_mut()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// Sets an attribute.
    pub fn set_attr(&mut self, name: impl Into<String>, value: impl Into<Attr>) {
        self.cache.clear();
        let name = name.into();
        let value = value.into();
        match self.attributes.iter_mut().find(|(k, _)| *k == name) {
            Some(slot) => slot.1 = value,
            None => self.attributes.push((name, value)),
        }
    }

    /// Removes and returns an attribute.
    pub fn remove_attr(&mut self, name: &str) -> Option<Attr> {
        self.cache.clear();
        let at = self.attributes.iter().position(|(k, _)| k == name)?;
        Some(self.attributes.remove(at).1)
    }

    /// All attributes in insertion order.
    pub fn attributes(&self) -> &[(String, Attr)] {
        &self.attributes
    }

    /// The `name` attribute as a string (variables, blocks, macros, ...).
    pub fn name_attr(&self) -> Option<&str> {
        self.attr("name").and_then(Attr::as_str)
    }

    /// A boolean attribute, `false` when missing.
    pub fn flag(&self, name: &str) -> bool {
        self.attr(name).and_then(Attr::as_bool).unwrap_or(false)
    }

    /// Internal parser-only state is stored in attributes starting with `_`;
    /// they do not exist in PHP as attributes and are hidden from dumps.
    pub fn is_internal_attr(name: &str) -> bool {
        name.starts_with('_')
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    fn leaf() -> Node {
        Node::new(NodeKind::ConstantExpression, Vec::new(), Vec::new(), 1)
    }

    #[test]
    fn computes_once_and_ignores_other_types() {
        let n = leaf();
        assert_eq!(n.cache().get_or_init(|| 7_u32), Some(&7));
        assert_eq!(n.cache().get_or_init(|| 9_u32), Some(&7));
        assert_eq!(n.cache().get_or_init(|| "x".to_owned()), None);
    }

    #[test]
    fn clone_starts_empty_and_mutation_clears() {
        let mut n = leaf();
        assert_eq!(n.cache().get_or_init(|| 1_u8), Some(&1));
        let copy = n.clone();
        assert_eq!(copy.cache().get_or_init(|| 2_u8), Some(&2));
        n.set_attr("name", "a");
        assert_eq!(n.cache().get_or_init(|| 3_u8), Some(&3));
    }
}
