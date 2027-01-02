//! A loaded template: the parsed module and what the interpreter needs from it.

use crate::ast::{Node, NodeKind};
use crate::deprecation::Deprecation;
use crate::source::Source;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A parsed, escaper-processed template.
#[derive(Debug)]
pub struct Template {
    /// Process-unique identity (keys the per-render macro tables).
    pub(crate) id: u64,
    /// The `embed` index of an embedded template (`None` for a regular template).
    pub(crate) index: Option<i64>,
    pub(crate) embeds: super::embed::Embeds,
    usage: std::sync::OnceLock<crate::sandbox::Usage>,
    pub(crate) name: String,
    pub(crate) source: Source,
    pub(crate) node: Node,
    block_indices: HashMap<String, (usize, usize)>,
    macro_indices: HashMap<String, usize>,
    pub(crate) deprecations: Vec<Deprecation>,
    /// The body has an `import` or `from` tag, whose namespaces only live while it renders.
    pub(crate) imports_macros: bool,
}

impl Template {
    pub(crate) fn new(source: Source, node: Node, deprecations: Vec<Deprecation>) -> Self {
        Self::with_index(source, node, deprecations, None)
    }

    fn with_index(
        source: Source,
        node: Node,
        deprecations: Vec<Deprecation>,
        index: Option<i64>,
    ) -> Self {
        let mut block_indices = HashMap::new();
        if let Some(blocks) = node.node("blocks") {
            for (block_index, (name, wrapper)) in blocks.children().iter().enumerate() {
                if let Some(child_index) = wrapper
                    .children()
                    .iter()
                    .position(|(_, child)| child.kind() == NodeKind::BlockNode)
                {
                    block_indices
                        .entry(name.clone())
                        .or_insert((block_index, child_index));
                }
            }
        }
        let mut macro_indices = HashMap::new();
        if let Some(macros) = node.node("macros") {
            for (index, (name, _)) in macros.children().iter().enumerate() {
                macro_indices.entry(name.clone()).or_insert(index);
            }
        }
        let imports_macros = node.node("body").is_some_and(imports_macros);
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            index,
            embeds: super::embed::Embeds::None,
            usage: std::sync::OnceLock::new(),
            name: source.name().to_owned(),
            source,
            node,
            block_indices,
            macro_indices,
            deprecations,
            imports_macros,
        }
    }

    /// The tags, filters, functions and tests the template uses (computed once).
    pub(crate) fn sandbox_usage(&self) -> &crate::sandbox::Usage {
        self.usage
            .get_or_init(|| crate::sandbox::Usage::collect(&self.node))
    }

    /// An embedded template (`{% embed %}`): shares the host source, runs its own module.
    pub(crate) fn embedded(source: Source, node: Node, index: i64) -> Self {
        Self::with_index(source, node, Vec::new(), Some(index))
    }

    pub(crate) fn embedded_template(&self, index: i64) -> Option<Arc<Template>> {
        self.embeds.get(index)
    }

    /// The template name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The template source.
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Deprecations triggered while the template was lexed, parsed and analysed.
    pub fn deprecations(&self) -> &[Deprecation] {
        &self.deprecations
    }

    pub(crate) fn body(&self) -> Option<&Node> {
        self.node.node("body")
    }

    /// No `use` tags and no blocks: the template contributes nothing to the block table.
    pub(crate) fn has_no_blocks(&self) -> bool {
        let empty = |name: &str| self.node.node(name).is_none_or(Node::is_empty);
        empty("blocks") && empty("traits")
    }

    pub(crate) fn parent_node(&self) -> Option<&Node> {
        self.node.node("parent")
    }

    pub(crate) fn block(&self, name: &str) -> Option<&Node> {
        let (block_index, child_index) = *self.block_indices.get(name)?;
        self.node
            .node("blocks")?
            .children()
            .get(block_index)?
            .1
            .children()
            .get(child_index)
            .map(|(_, block)| block)
    }

    /// The macro declared as `name` (`MacroNode`), exact name only.
    pub(crate) fn macro_node(&self, name: &str) -> Option<&Node> {
        let index = *self.macro_indices.get(name)?;
        self.node
            .node("macros")?
            .children()
            .get(index)
            .map(|(_, node)| node)
    }

    pub(crate) fn macros(&self) -> Vec<(&str, &Node)> {
        self.node
            .node("macros")
            .map(|m| m.children().iter().map(|(k, n)| (k.as_str(), n)).collect())
            .unwrap_or_default()
    }

    /// The `use` tags: nodes with a `template` expression and alias `targets`.
    pub(crate) fn traits(&self) -> Vec<&Node> {
        self.node
            .node("traits")
            .map(|t| t.children().iter().map(|(_, n)| n).collect())
            .unwrap_or_default()
    }

    /// `isTraitable()`: no parent, no macros and nothing but blocks and `use` tags.
    pub(crate) fn traitable(&self) -> bool {
        if self.parent_node().is_some() {
            return false;
        }
        if self
            .node
            .node("macros")
            .is_some_and(|m| !m.children().is_empty())
        {
            return false;
        }
        self.body().is_none_or(only_empty_nested)
    }

    /// Whether this template itself (not a parent) defines block `name`.
    pub fn has_block_own(&self, name: &str) -> bool {
        self.block(name).is_some()
    }

    /// The blocks this template defines.
    pub fn block_names(&self) -> Vec<String> {
        self.node
            .node("blocks")
            .map(|b| b.children().iter().map(|(k, _)| k.clone()).collect())
            .unwrap_or_default()
    }
}

/// The body is `BodyNode[Nodes[...]]`: every statement must be childless (text, no-ops).
fn only_empty_nested(body: &Node) -> bool {
    body.children().iter().all(|(_, wrapper)| {
        if wrapper.children().is_empty() {
            return true;
        }
        wrapper
            .children()
            .iter()
            .all(|(_, n)| n.children().is_empty())
    })
}

fn imports_macros(node: &Node) -> bool {
    (node.kind() == NodeKind::AssignMacroVariable && node.flag("global"))
        || node
            .children()
            .iter()
            .any(|(_, child)| imports_macros(child))
}
