//! Parser state that tags manipulate: blocks, macros, imports, scopes, parent.

use super::Parser;
use super::state::{DocTarget, Symbol};
use crate::ast::{Node, NodeKind};
use crate::deprecation::Deprecation;
use crate::error::Error;

impl Parser<'_> {
    /// `peekBlockStack()`.
    pub fn peek_block_stack(&self) -> Option<&str> {
        self.state.block_stack.last().map(String::as_str)
    }

    /// Enters block `name`.
    pub fn push_block_stack(&mut self, name: &str) {
        self.state.block_stack.push(name.to_owned());
    }

    /// Leaves the innermost block.
    pub fn pop_block_stack(&mut self) {
        self.state.block_stack.pop();
    }

    /// `setBlock()`: registers a block; its body is filled in by [`Self::set_block_body`].
    pub fn set_block(&mut self, name: &str, mut block: Node) -> Result<(), Error> {
        if let Some((_, existing)) = self.state.blocks.iter().find(|(n, _)| n == name) {
            return Err(self.error(
                format!(
                    "The block '{name}' has already been defined line {}.",
                    existing.line()
                ),
                self.stream.current().line(),
            ));
        }
        let line = block.line();
        self.keep_autoescape_strategy(&mut block);
        self.state.blocks.push((
            name.to_owned(),
            Node::new(NodeKind::BodyNode, vec![("0".into(), block)], vec![], line),
        ));
        Ok(())
    }

    /// Sets the `body` child of an already registered block.
    pub fn set_block_body(&mut self, name: &str, body: Node) {
        if let Some(block) = self.block_node_mut(name) {
            block.set_node("body", body);
        }
    }

    fn block_node_mut(&mut self, name: &str) -> Option<&mut Node> {
        self.state
            .blocks
            .iter_mut()
            .find(|(n, _)| n == name)
            .and_then(|(_, wrapper)| wrapper.node_mut("0"))
    }

    /// Records where the documentation of the current tag must end up.
    pub fn set_block_documentation_target(&mut self, name: &str) {
        self.set_doc_target(DocTarget::Block(name.to_owned()));
    }

    /// Marks macro `name` as the target of the next doc comment.
    pub fn set_macro_documentation_target(&mut self, name: &str) {
        self.set_doc_target(DocTarget::Macro(name.to_owned()));
    }

    fn set_doc_target(&mut self, target: DocTarget) {
        if let Some(slot) = self.state.doc_targets.last_mut()
            && slot.is_none()
        {
            *slot = Some(target);
        }
    }

    pub(super) fn move_documentation(&mut self, source: &mut Node, target: &DocTarget) {
        let Some(doc) = source.documentation().map(str::to_owned) else {
            return;
        };
        let node = match target {
            DocTarget::Block(name) => self.block_node_mut(name),
            DocTarget::Macro(name) => self
                .state
                .macros
                .iter_mut()
                .find(|(n, _)| n == name)
                .map(|(_, n)| n),
        };
        if let Some(node) = node {
            if std::ptr::eq(node, source) {
                return;
            }
            let combined = match node.documentation() {
                Some(current) => format!("{doc}\n{current}"),
                None => doc,
            };
            node.set_documentation(Some(combined));
            source.set_documentation(None);
        }
    }

    /// `setMacro()`.
    pub fn set_macro(&mut self, name: &str, mut node: Node) {
        self.keep_autoescape_strategy(&mut node);
        if let Some((_, previous)) = self.state.macros.iter().find(|(n, _)| n == name) {
            self.deprecate(Deprecation::twig(
                "3.29",
                format!(
                    "Defining the macro \"{name}\" more than once in \"{}\" is deprecated and will throw a SyntaxError in Twig 4.0 (previous definition at line {}, new definition at line {}). The last definition is used in Twig 3.",
                    self.stream.source().name(),
                    previous.line(),
                    node.line()
                ),
            ));
        }
        match self.state.macros.iter_mut().find(|(n, _)| n == name) {
            Some(slot) => slot.1 = node,
            None => self.state.macros.push((name.to_owned(), node)),
        }
    }

    /// Registers a block imported with `use`.
    pub fn add_trait(&mut self, node: Node) {
        self.state.traits.push(node);
    }

    /// `embedTemplate()`.
    pub fn embed_template(&mut self, mut template: Node) -> i64 {
        self.last_embed_index += 1;
        template.set_attr("index", crate::ast::Attr::Int(self.last_embed_index));
        self.state.embedded_templates.push(template);
        self.last_embed_index
    }

    /// `addImportedSymbol()`.
    pub fn add_imported_symbol(
        &mut self,
        kind: &str,
        alias: &str,
        name: Option<&str>,
        node: Option<Node>,
    ) {
        if let Some(scope) = self.state.imported.first_mut() {
            scope.retain(|(k, a, _, _)| !(k == kind && a == alias));
            scope.push((
                kind.to_owned(),
                alias.to_owned(),
                name.map(str::to_owned),
                node,
            ));
        }
    }

    /// `getImportedSymbol()`: `(name, internal reference)`.
    pub fn imported_symbol(
        &self,
        kind: &str,
        alias: &str,
    ) -> Option<(Option<String>, Option<Node>)> {
        let find = |scope: &Vec<Symbol>| {
            scope
                .iter()
                .find(|(k, a, _, _)| k == kind && a == alias)
                .map(|(_, _, n, node)| (n.clone(), node.clone()))
        };
        self.state
            .imported
            .first()
            .and_then(find)
            .or_else(|| self.state.imported.last().and_then(find))
    }

    /// Whether parsing is outside blocks, macros and embeds.
    pub fn is_main_scope(&self) -> bool {
        self.state.imported.len() == 1
    }

    /// Opens a scope for temporary variables.
    pub fn push_local_scope(&mut self) {
        self.state.imported.insert(0, Vec::new());
    }

    /// Closes the innermost local scope.
    pub fn pop_local_scope(&mut self) {
        if !self.state.imported.is_empty() {
            self.state.imported.remove(0);
        }
    }

    /// `hasInheritance()`.
    pub fn has_inheritance(&self) -> bool {
        self.state.parent.is_some() || !self.state.traits.is_empty()
    }

    /// `setParent()`: the first parent wins when `throw_on_multiple` is false.
    pub fn set_parent(&mut self, parent: Node, throw_on_multiple: bool) -> Result<(), Error> {
        if self.state.parent.is_some() {
            if !throw_on_multiple {
                return Ok(());
            }
            return Err(self.error("Multiple extends tags are forbidden.", parent.line()));
        }
        self.state.parent = Some(parent);
        Ok(())
    }
}
