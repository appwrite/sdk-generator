use crate::ast::{Attr, Node};
use crate::deprecation::Deprecation;
use crate::source::Source;

/// A parsed template (`Twig\Node\ModuleNode` plus the context of the parse).
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    node: Node,
    source: Source,
    deprecations: Vec<Deprecation>,
}

impl Module {
    /// Wraps a parsed template with its source and the deprecations found while parsing.
    pub fn new(node: Node, source: Source, deprecations: Vec<Deprecation>) -> Self {
        Self {
            node,
            source,
            deprecations,
        }
    }

    /// The `ModuleNode`.
    pub fn node(&self) -> &Node {
        &self.node
    }

    /// The root node, consuming the module.
    pub fn into_node(self) -> Node {
        self.node
    }

    /// The template source.
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Deprecations triggered while lexing and parsing the template.
    pub fn deprecations(&self) -> &[Deprecation] {
        &self.deprecations
    }

    /// The template body (`BodyNode`).
    pub fn body(&self) -> Option<&Node> {
        self.node.node("body")
    }

    /// The blocks defined by the template, keyed by name.
    pub fn blocks(&self) -> Option<&Node> {
        self.node.node("blocks")
    }

    /// The macros defined by the template, keyed by name.
    pub fn macros(&self) -> Option<&Node> {
        self.node.node("macros")
    }

    /// The parent template expression (`extends`), if any.
    pub fn parent(&self) -> Option<&Node> {
        self.node.node("parent")
    }

    /// The traits imported with `use`.
    pub fn traits(&self) -> Option<&Node> {
        self.node.node("traits")
    }

    /// The templates defined by `embed` tags.
    pub fn embedded_templates(&self) -> Option<&Node> {
        self.node.attr("embedded_templates").and_then(Attr::as_node)
    }
}
