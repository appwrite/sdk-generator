//! `Twig\NodeVisitor\CorrectnessNodeVisitor`: structural checks after parsing.

use crate::ast::stmt::is_blank_text;
use crate::ast::{Node, NodeKind, NodeVisitor, VisitContext};
use crate::deprecation::Deprecation;
use crate::error::Error;
use std::collections::HashSet;

const ROOT: &str = "_root";

/// Validates `extends`, block nesting and macro call syntax.
#[derive(Default)]
pub struct CorrectnessNodeVisitor {
    reported_macro_call_sites: HashSet<String>,
    tag_stack: Vec<(String, usize)>,
    has_parent: bool,
    block_depth: usize,
    macro_depth: usize,
    capturing_depth: usize,
    has_extends: bool,
}

impl CorrectnessNodeVisitor {
    /// A visitor that rejects calls that are only valid in `{% block %}` or macro scope.
    pub fn new() -> Self {
        Self::default()
    }

    fn reset(&mut self) {
        *self = Self::default();
    }

    fn enter_module(&mut self, mut node: Node, ctx: &VisitContext<'_>) -> Result<Node, Error> {
        self.reset();
        self.has_parent = node.has_node("parent");
        let has_parent = self.has_parent;
        let mut result = Ok(());
        if let Some(body) = node.node_mut("body").and_then(|b| b.node_mut("0")) {
            if body.kind() == NodeKind::Nodes {
                for (_, child) in body.children_mut() {
                    if let Err(e) = Self::mark_root(child, has_parent, ctx) {
                        result = Err(e);
                        break;
                    }
                }
            } else {
                result = Self::mark_root(body, has_parent, ctx);
            }
        }
        result.map(|()| node)
    }

    fn mark_root(n: &mut Node, has_parent: bool, ctx: &VisitContext<'_>) -> Result<(), Error> {
        if has_parent && !is_empty_output_node(n) {
            return Err(ctx.syntax_error(
                "A template that extends another one cannot include content outside Twig blocks. Did you forget to put the content inside a {% block %} tag?",
                n.line(),
            ));
        }
        n.set_attr(ROOT, true);
        Ok(())
    }

    fn unmark_roots(node: &mut Node) {
        if let Some(body) = node.node_mut("body").and_then(|b| b.node_mut("0")) {
            body.remove_attr(ROOT);
            for (_, child) in body.children_mut() {
                child.remove_attr(ROOT);
            }
        }
    }

    fn enter_scope(&mut self, node: &Node) {
        if node.kind().is_capture() {
            self.capturing_depth += 1;
        }
        match node.kind() {
            NodeKind::BlockNode => self.block_depth += 1,
            NodeKind::MacroNode => self.macro_depth += 1,
            kind if kind != NodeKind::BlockReferenceNode => {
                if let Some(tag) = node.tag().filter(|t| !t.is_empty()) {
                    self.tag_stack.push((tag.to_owned(), node.line()));
                }
            }
            _ => {}
        }
    }

    fn leave_scope(&mut self, node: &Node) {
        if node.kind().is_capture() {
            self.capturing_depth = self.capturing_depth.saturating_sub(1);
        }
        match node.kind() {
            NodeKind::BlockNode => self.block_depth = self.block_depth.saturating_sub(1),
            NodeKind::MacroNode => self.macro_depth = self.macro_depth.saturating_sub(1),
            kind if kind != NodeKind::BlockReferenceNode
                && node.tag().is_some_and(|t| !t.is_empty()) =>
            {
                self.tag_stack.pop();
            }
            _ => {}
        }
    }

    fn check_macro_call_parentheses(&mut self, node: &Node, ctx: &VisitContext<'_>) {
        if node.flag("_has_call_parentheses") || node.flag("_defined_test") {
            return;
        }
        let source_name = ctx.source.name();
        let line = node.line();
        let name = node.name_attr();
        let site = format!("{source_name}\0{line}\0{}", name.unwrap_or(""));
        if !self.reported_macro_call_sites.insert(site) {
            return;
        }
        let message = match name {
            None => format!(
                "Omitting parentheses when calling a macro is deprecated and will throw a SyntaxError in Twig 4.0; add parentheses after the macro name in \"{source_name}\" at line {line}."
            ),
            Some(n) => format!(
                "Omitting parentheses when calling the macro \"{n}\" is deprecated and will throw a SyntaxError in Twig 4.0; add parentheses after the macro name in \"{source_name}\" at line {line}."
            ),
        };
        ctx.deprecate(Deprecation::twig("3.29", message));
    }

    fn check_config_tag(&mut self, node: &Node, ctx: &VisitContext<'_>) -> Result<(), Error> {
        let tag = node.tag().unwrap_or("");
        if tag == "extends" {
            if self.block_depth > 0 {
                return Err(ctx.syntax_error("Cannot use \"extend\" in a block.", node.line()));
            }
            if self.macro_depth > 0 {
                return Err(ctx.syntax_error("Cannot use \"extend\" in a macro.", node.line()));
            }
            if self.has_extends {
                return Err(ctx.syntax_error("Multiple extends tags are forbidden.", node.line()));
            }
            self.has_extends = true;
        }
        if !node.flag(ROOT) {
            ctx.deprecate(Deprecation::twig(
                "3.28",
                format!(
                    "Using the \"{tag}\" tag outside the root of a template is deprecated in {} at line {}.",
                    ctx.source.name(),
                    node.line()
                ),
            ));
        }
        Ok(())
    }

    fn check_block_definition_nesting(
        &self,
        node: &Node,
        ctx: &VisitContext<'_>,
    ) -> Result<(), Error> {
        if !self.has_parent
            || self.block_depth > 0
            || self.macro_depth > 0
            || self.capturing_depth > 0
        {
            return Ok(());
        }
        match self.tag_stack.last() {
            None => Ok(()),
            Some((tag, line)) => Err(ctx.syntax_error(
                format!("A \"block\" tag cannot be under a \"{tag}\" tag (line {line})."),
                node.line(),
            )),
        }
    }
}

fn is_empty_output_node(node: &Node) -> bool {
    let kind = node.kind();
    if kind.is_capture() {
        // a "block" tag in such a node will serve as a block definition AND be displayed in place as well
        return true;
    }
    if kind == NodeKind::TextNode {
        return is_blank_text(node);
    }
    if kind != NodeKind::BlockReferenceNode && kind.is_output() {
        return false;
    }
    node.children().iter().all(|(_, n)| is_empty_output_node(n))
}

impl NodeVisitor for CorrectnessNodeVisitor {
    fn enter_node(&mut self, node: Node, ctx: &VisitContext<'_>) -> Result<Node, Error> {
        if node.kind() == NodeKind::ModuleNode {
            return self.enter_module(node, ctx);
        }
        self.enter_scope(&node);
        if node.kind().is_config() {
            self.check_config_tag(&node, ctx)?;
        }
        if node.kind() == NodeKind::MacroReferenceExpression {
            self.check_macro_call_parentheses(&node, ctx);
        }
        if node.kind() == NodeKind::BlockReferenceNode {
            self.check_block_definition_nesting(&node, ctx)?;
        }
        Ok(node)
    }

    fn leave_node(&mut self, node: Node, _ctx: &VisitContext<'_>) -> Result<Option<Node>, Error> {
        if node.kind() == NodeKind::ModuleNode {
            self.reset();
            let mut node = node;
            Self::unmark_roots(&mut node);
            return Ok(Some(node));
        }
        self.leave_scope(&node);
        Ok(Some(node))
    }

    fn priority(&self) -> i32 {
        -255
    }
}
