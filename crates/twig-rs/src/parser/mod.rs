//! The parser (`Twig\Parser`): token stream to AST.
//!
//! Expressions use a Pratt parser driven by the operators registered in the
//! [`Environment`]; tags use [`tags::TokenParser`]. Unknown tags and callables are
//! syntax errors, so parsing needs the environment.

mod callables;
pub(crate) mod docs;
mod expression;
#[doc(hidden)]
pub mod operators;
mod precedence;
mod scope;
mod state;
pub mod tags;
pub(crate) mod util;

pub use callables::{Param, extract_arguments};
pub use state::EndTest;
pub use util::is_name;

use crate::ast::stmt::{body, is_blank_text, macros, module, nodes_or_empty};
use crate::ast::{Attr, Node, NodeKind, NodeTraverser, VisitContext, expr, stmt};
use crate::deprecation::Deprecation;
use crate::env::Environment;
use crate::error::Error;
use crate::token::{Token, TokenStream, TokenType, Values};
use state::State;
use std::cell::RefCell;

/// Parses one token stream into a `ModuleNode`.
pub struct Parser<'env> {
    env: &'env Environment,
    stream: TokenStream,
    state: State,
    stack: Vec<State>,
    last_embed_index: i64,
    macro_namespaces: usize,
    depth: usize,
    /// The strategies of the enclosing `autoescape` tags. Not part of [`State`]: templates
    /// embedded in the current one are parsed from the same stream and keep them.
    autoescape_stack: Vec<Attr>,
    deprecations: RefCell<Vec<Deprecation>>,
}

impl<'env> Parser<'env> {
    /// A parser over `stream` using the extensions of `env`.
    pub fn new(env: &'env Environment, stream: TokenStream) -> Self {
        let deprecations = stream.deprecations().to_vec();
        Self {
            env,
            stream,
            state: State::default(),
            stack: Vec::new(),
            last_embed_index: 0,
            macro_namespaces: 0,
            depth: 0,
            autoescape_stack: Vec::new(),
            deprecations: RefCell::new(deprecations),
        }
    }

    /// `pushAutoescapeStrategy()`: entering an `autoescape` tag.
    pub fn push_autoescape_strategy(&mut self, strategy: Attr) {
        self.autoescape_stack.push(strategy);
    }

    /// `popAutoescapeStrategy()`: leaving an `autoescape` tag.
    pub fn pop_autoescape_strategy(&mut self) {
        self.autoescape_stack.pop();
    }

    /// Records the enclosing strategy on a node whose code runs outside the `autoescape` tag.
    fn keep_autoescape_strategy(&self, node: &mut Node) {
        if let Some(strategy) = self.autoescape_stack.last() {
            node.set_attr("autoescape", strategy.clone());
        }
    }

    /// A fresh identifier for the macro namespace variable of a `from` tag. PHP lazily names
    /// the shared `MacroVariable` object at compile time; cloned nodes need it up front.
    pub fn next_macro_namespace_id(&mut self) -> String {
        self.macro_namespaces += 1;
        format!("__from_{}", self.macro_namespaces)
    }

    /// The environment being parsed for.
    pub fn environment(&self) -> &'env Environment {
        self.env
    }

    /// The token stream.
    pub fn stream(&self) -> &TokenStream {
        &self.stream
    }

    /// The token stream, mutably.
    pub fn stream_mut(&mut self) -> &mut TokenStream {
        &mut self.stream
    }

    /// The token at the stream cursor.
    pub fn current_token(&self) -> &Token {
        self.stream.current()
    }

    /// The deprecations collected so far.
    pub fn take_deprecations(&mut self) -> Vec<Deprecation> {
        std::mem::take(&mut *self.deprecations.borrow_mut())
    }

    /// Records a deprecation found while parsing.
    pub fn deprecate(&self, deprecation: Deprecation) {
        self.deprecations.borrow_mut().push(deprecation);
    }

    /// A syntax error at `line` in the current source.
    pub fn error(&self, message: impl Into<String>, line: usize) -> Error {
        Error::syntax(message)
            .at_line(line)
            .in_source(self.stream.source())
    }

    /// Consumes a token of `token_type` or fails with a syntax error.
    pub fn expect(&mut self, token_type: TokenType) -> Result<Token, Error> {
        self.stream.expect(token_type, Values::Any, None)
    }

    /// Consumes a token of `token_type` with the given value or fails.
    pub fn expect_value(&mut self, token_type: TokenType, value: &str) -> Result<Token, Error> {
        self.stream.expect(token_type, Values::One(value), None)
    }

    /// Like `expect_value`, with a custom error message.
    pub fn expect_msg(
        &mut self,
        token_type: TokenType,
        value: Values<'_>,
        message: &str,
    ) -> Result<Token, Error> {
        self.stream.expect(token_type, value, Some(message))
    }

    /// Consumes the current token only if it matches.
    pub fn next_if(
        &mut self,
        token_type: TokenType,
        value: Values<'_>,
    ) -> Result<Option<Token>, Error> {
        self.stream.next_if(token_type, value)
    }

    /// Consumes the current token only if it is the name `name`.
    pub fn next_if_name(&mut self, name: &str) -> Result<Option<Token>, Error> {
        self.stream.next_if(TokenType::Name, Values::One(name))
    }

    /// Whether the current token matches, without consuming it.
    pub fn test(&self, token_type: TokenType, value: Values<'_>) -> bool {
        self.stream.test(token_type, value)
    }

    /// Parses the whole stream into a `ModuleNode`.
    pub fn parse_module(&mut self) -> Result<Node, Error> {
        self.parse(None, false)
    }

    /// `Parser::parse()`.
    pub fn parse(&mut self, test: Option<&EndTest<'_>>, drop_needle: bool) -> Result<Node, Error> {
        let embedded_parent = self.state.embedded_template_parent.take();
        if self.stack.is_empty() {
            self.last_embed_index = 0;
        }
        let previous = std::mem::take(&mut self.state);
        self.stack.push(previous);

        let body_node = match self.subparse(test, drop_needle) {
            Ok(n) => n,
            Err(mut e) => {
                if e.template_name().is_none() {
                    e.set_source(Some(self.stream.source()));
                }
                if e.template_line().is_none_or(|l| l == 0) {
                    e.set_template_line(Some(self.stream.current().line()));
                }
                return Err(e);
            }
        };
        if let Some(parent) = embedded_parent {
            self.state.parent = Some(parent);
        }
        let mut body_node = body_node;
        if self.state.parent.is_some() {
            body_node = cleanup_body_for_child_templates(body_node);
        }
        let st = std::mem::take(&mut self.state);
        let blocks = nodes_or_empty_keyed(st.blocks);
        let traits = nodes_or_empty(st.traits, 0);
        let embedded = nodes_or_empty(st.embedded_templates, 0);
        let mut module_node = module(
            body(vec![body_node], 0),
            st.parent,
            blocks,
            macros(st.macros),
            traits,
            embedded,
        );
        strip_parse_marks(&mut module_node);
        self.keep_autoescape_strategy(&mut module_node);
        let visitors = self.env.node_visitors();
        let mut traverser = NodeTraverser::new(visitors);
        let source = self.stream.source().clone();
        let ctx = VisitContext {
            env: self.env,
            source: &source,
            deprecations: &self.deprecations,
        };
        let module_node = traverser.traverse(module_node, &ctx)?;
        if let Some(previous) = self.stack.pop() {
            self.state = previous;
        }
        Ok(module_node)
    }

    /// `Parser::parseEmbeddedTemplate()`.
    pub fn parse_embedded_template(
        &mut self,
        parent: Node,
        test: &EndTest<'_>,
    ) -> Result<Node, Error> {
        let previous = self.state.embedded_template_parent.replace(parent);
        let result = self.parse(Some(test), true);
        self.state.embedded_template_parent = previous;
        result
    }

    /// Enters one level of expression or tag nesting (`Limits::max_nesting`).
    fn enter_nesting(&mut self, extra: usize) -> Result<(), Error> {
        let max = self.env.limits().max_nesting;
        if self.depth + extra >= max {
            return Err(self.error(
                format!("Templates cannot be nested more than {max} levels deep."),
                self.stream.current().line(),
            ));
        }
        Ok(())
    }

    /// `Parser::subparse()`.
    pub fn subparse(
        &mut self,
        test: Option<&EndTest<'_>>,
        drop_needle: bool,
    ) -> Result<Node, Error> {
        self.enter_nesting(0)?;
        self.depth += 1;
        let result = self.subparse_inner(test, drop_needle);
        self.depth -= 1;
        result
    }

    fn subparse_inner(
        &mut self,
        test: Option<&EndTest<'_>>,
        drop_needle: bool,
    ) -> Result<Node, Error> {
        let lineno = self.stream.current().line();
        let mut rv: Vec<Node> = Vec::new();
        while !self.stream.is_eof() {
            let current = self.stream.current().clone();
            match current.token_type() {
                TokenType::Text => {
                    let token = self.stream.next()?;
                    rv.push(stmt::text(token.str_value(), token.line()));
                }
                TokenType::VarStart => {
                    let token = self.stream.next()?;
                    let expression = self.parse_expression(0)?;
                    self.expect(TokenType::VarEnd)?;
                    let mut node = stmt::print(expression, token.line());
                    docs::add(&mut node, &[&token]);
                    rv.push(node);
                }
                TokenType::BlockStart => {
                    let start = self.stream.next()?;
                    let token = self.stream.current().clone();
                    if !token.test_type(TokenType::Name) {
                        return Err(self.error("A block must start with a tag name.", token.line()));
                    }
                    if let Some(t) = test
                        && (t.test)(&token)
                    {
                        if drop_needle {
                            self.stream.next()?;
                        }
                        return Ok(single_or_nodes(rv, lineno));
                    }
                    let Some(subparser) = self.env.token_parser(token.str_value()) else {
                        return Err(self.unknown_tag_error(&token, test, lineno));
                    };
                    self.stream.next()?;
                    let index = self.state.doc_targets.len();
                    self.state.doc_targets.push(None);
                    let parsed = subparser.parse(self, token.clone());
                    let target = self.state.doc_targets.get(index).cloned().flatten();
                    self.state.doc_targets.truncate(index);
                    let mut node = parsed?;
                    node.set_tag(subparser.tag());
                    docs::add(&mut node, &[&start]);
                    if let Some(target) = target {
                        self.move_documentation(&mut node, &target);
                    }
                    rv.push(node);
                }
                _ => {
                    return Err(self.error(
                        "The lexer or the parser ended up in an unsupported state.",
                        current.line(),
                    ));
                }
            }
        }
        Ok(single_or_nodes(rv, lineno))
    }

    fn unknown_tag_error(&self, token: &Token, test: Option<&EndTest<'_>>, lineno: usize) -> Error {
        let name = token.str_value();
        if let Some(test) = test {
            let mut e = self.error(format!("Unexpected \"{name}\" tag"), token.line());
            if let Some(tag) = test.tag {
                e.append_message(&format!(
                    " (expecting closing tag for the \"{tag}\" tag defined near line {lineno})."
                ));
            }
            e
        } else {
            let mut e = self.error(format!("Unknown \"{name}\" tag."), token.line());
            let names = self.env.token_parser_names();
            e.add_suggestions(name, &names.iter().map(String::as_str).collect::<Vec<_>>());
            e
        }
    }

    /// Whether unknown callables are tolerated (inside a discarded `guard` branch).
    pub fn should_ignore_unknown_callables(&self) -> bool {
        self.state.ignore_unknown
    }

    /// `subparseIgnoreUnknownTwigCallables()`: parses and discards a part of the template.
    pub fn subparse_ignore_unknown_callables(
        &mut self,
        test: &EndTest<'_>,
        drop_needle: bool,
    ) -> Result<(), Error> {
        let previous = self.state.ignore_unknown;
        let snapshot = self.state.snapshot();
        self.state.ignore_unknown = true;
        let result = self.subparse(Some(test), drop_needle);
        self.state.restore(snapshot);
        self.state.ignore_unknown = previous;
        result.map(|_| ())
    }
}

fn single_or_nodes(mut rv: Vec<Node>, line: usize) -> Node {
    if rv.len() == 1 {
        return rv.remove(0);
    }
    expr::nodes(rv, line)
}

fn nodes_or_empty_keyed(items: Vec<(String, Node)>) -> Node {
    if items.is_empty() {
        expr::empty_node(0)
    } else {
        Node::new(NodeKind::Nodes, items, vec![], 0)
    }
}

/// `cleanupBodyForChildTemplates()`.
fn cleanup_body_for_child_templates(mut body: Node) -> Node {
    let blank = |n: &Node| {
        n.kind() == NodeKind::BlockReferenceNode
            || (n.kind() == NodeKind::TextNode && is_blank_text(n))
    };
    if blank(&body) {
        return expr::empty_node(0);
    }
    if body.kind() != NodeKind::Nodes {
        suppress_nested_blank_text_nodes(&mut body);
        return body;
    }
    body.children_mut().retain(|(_, n)| !blank(n));
    for (_, child) in body.children_mut() {
        suppress_nested_blank_text_nodes(child);
    }
    body
}

/// Keeps blank text nested in tags outside of blocks out of a child template's output; captured
/// text stays.
fn suppress_nested_blank_text_nodes(node: &mut Node) {
    if matches!(
        node.kind(),
        NodeKind::SetNode | NodeKind::BlockReferenceNode
    ) {
        return;
    }
    for (_, child) in node.children_mut() {
        if child.kind() == NodeKind::TextNode && is_blank_text(child) {
            child.set_attr("is_output_suppressed", true);
        } else {
            suppress_nested_blank_text_nodes(child);
        }
    }
}

fn strip_parse_marks(node: &mut Node) {
    node.remove_attr("_ep");
    for (_, child) in node.children_mut() {
        strip_parse_marks(child);
    }
}

#[cfg(test)]
mod tests;
