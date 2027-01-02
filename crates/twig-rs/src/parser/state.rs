//! Per-parse mutable state (what `Parser::parse()` saves on its stack).

use crate::ast::Node;
use crate::token::Token;

/// An imported symbol: `(kind, alias, macro name, internal reference)`.
pub(super) type Symbol = (String, String, Option<String>, Option<Node>);

/// Where the documentation comment of a tag is moved after parsing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum DocTarget {
    Block(String),
    Macro(String),
}

/// Decides whether a `{% tag %}` token ends the current `subparse()`.
pub struct EndTest<'a> {
    /// The tag that opened the construct, for the "expecting closing tag" hint.
    pub tag: Option<&'a str>,
    /// Tells whether a token ends the current body.
    pub test: &'a dyn Fn(&Token) -> bool,
}

impl<'a> EndTest<'a> {
    /// An end test for `tag` using `test`.
    pub fn new(tag: &'a str, test: &'a dyn Fn(&Token) -> bool) -> Self {
        Self {
            tag: Some(tag),
            test,
        }
    }
}

pub(super) struct State {
    pub parent: Option<Node>,
    pub blocks: Vec<(String, Node)>,
    pub block_stack: Vec<String>,
    pub doc_targets: Vec<Option<DocTarget>>,
    pub macros: Vec<(String, Node)>,
    pub imported: Vec<Vec<Symbol>>,
    pub traits: Vec<Node>,
    pub embedded_templates: Vec<Node>,
    pub ignore_unknown: bool,
    pub embedded_template_parent: Option<Node>,
}

impl Default for State {
    fn default() -> Self {
        State {
            parent: None,
            blocks: Vec::new(),
            block_stack: Vec::new(),
            doc_targets: Vec::new(),
            macros: Vec::new(),
            imported: vec![Vec::new()],
            traits: Vec::new(),
            embedded_templates: Vec::new(),
            ignore_unknown: false,
            embedded_template_parent: None,
        }
    }
}

/// The part of the state a discarded sub-parse must not leak.
pub(super) struct Snapshot {
    parent: Option<Node>,
    blocks: Vec<(String, Node)>,
    doc_targets: Vec<Option<DocTarget>>,
    macros: Vec<(String, Node)>,
    imported: Vec<Vec<Symbol>>,
    traits: Vec<Node>,
    embedded_templates: Vec<Node>,
}

impl State {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            parent: self.parent.clone(),
            blocks: self.blocks.clone(),
            doc_targets: self.doc_targets.clone(),
            macros: self.macros.clone(),
            imported: self.imported.clone(),
            traits: self.traits.clone(),
            embedded_templates: self.embedded_templates.clone(),
        }
    }

    pub fn restore(&mut self, s: Snapshot) {
        self.parent = s.parent;
        self.blocks = s.blocks;
        self.doc_targets = s.doc_targets;
        self.macros = s.macros;
        self.imported = s.imported;
        self.traits = s.traits;
        self.embedded_templates = s.embedded_templates;
    }
}
