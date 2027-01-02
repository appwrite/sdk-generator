//! `Twig\ExpressionParser\ExpressionParsers`.

use super::{ExpressionParser, InfixParser, PrefixParser};
use std::collections::HashMap;
use std::sync::Arc;

/// Identifies a registered parser (stable for the lifetime of the registry).
pub type ParserId = usize;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Group {
    Prefix,
    Infix,
}

/// Lookup of operators by token, in PHP's registration order semantics.
#[derive(Default)]
pub struct ExpressionParsers {
    parsers: Vec<ExpressionParser>,
    /// `(group, token) -> id`, plus the order in which groups and tokens appeared.
    by_name: HashMap<(Group, String), ParserId>,
    name_order: Vec<(Group, Vec<String>)>,
    by_class: Vec<(String, ParserId)>,
    precedence_changes: std::sync::OnceLock<Vec<(ParserId, Vec<ParserId>)>>,
}

impl ExpressionParsers {
    pub fn new(parsers: Vec<ExpressionParser>) -> Self {
        let mut set = Self::default();
        set.add(parsers);
        set
    }

    /// `ExpressionParsers::add()`.
    pub fn add(&mut self, parsers: Vec<ExpressionParser>) {
        self.precedence_changes = std::sync::OnceLock::new();
        for parser in parsers {
            let id = self.parsers.len();
            let group = match parser {
                ExpressionParser::Prefix(_) => Group::Prefix,
                ExpressionParser::Infix(_) => Group::Infix,
            };
            let class = parser.class_name().to_owned();
            let tokens = parser.operator_tokens();
            self.parsers.push(parser);
            match self.by_class.iter_mut().find(|(c, _)| *c == class) {
                Some(slot) => slot.1 = id,
                None => self.by_class.push((class, id)),
            }
            let order = match self.name_order.iter().position(|(g, _)| *g == group) {
                Some(i) => i,
                None => {
                    self.name_order.push((group, Vec::new()));
                    self.name_order.len() - 1
                }
            };
            for token in tokens {
                if self.by_name.insert((group, token.clone()), id).is_none() {
                    self.name_order[order].1.push(token);
                }
            }
        }
    }

    pub fn get(&self, id: ParserId) -> Option<&ExpressionParser> {
        self.parsers.get(id)
    }

    /// The prefix parser registered for `token`.
    pub fn prefix(&self, token: &str) -> Option<(ParserId, Arc<dyn PrefixParser>)> {
        let id = *self.by_name.get(&(Group::Prefix, token.to_owned()))?;
        match self.parsers.get(id)? {
            ExpressionParser::Prefix(p) => Some((id, p.clone())),
            ExpressionParser::Infix(_) => None,
        }
    }

    /// The infix parser registered for `token`.
    pub fn infix(&self, token: &str) -> Option<(ParserId, Arc<dyn InfixParser>)> {
        let id = *self.by_name.get(&(Group::Infix, token.to_owned()))?;
        match self.parsers.get(id)? {
            ExpressionParser::Infix(i) => Some((id, i.clone())),
            ExpressionParser::Prefix(_) => None,
        }
    }

    /// The prefix parser named `literal` (`LiteralExpressionParser`).
    pub fn literal(&self) -> Option<Arc<dyn PrefixParser>> {
        self.parsers.iter().rev().find_map(|p| match p {
            ExpressionParser::Prefix(p) if p.name() == "literal" => Some(p.clone()),
            _ => None,
        })
    }

    /// Unique parsers in PHP iteration order: by name (grouped by type), then by class.
    pub fn ids(&self) -> Vec<ParserId> {
        let mut seen = Vec::new();
        for (group, tokens) in &self.name_order {
            for token in tokens {
                if let Some(&id) = self.by_name.get(&(*group, token.clone()))
                    && !seen.contains(&id)
                {
                    seen.push(id);
                }
            }
        }
        for (_, id) in &self.by_class {
            if !seen.contains(id) {
                seen.push(*id);
            }
        }
        seen
    }

    pub fn iter(&self) -> impl Iterator<Item = &ExpressionParser> {
        self.ids().into_iter().filter_map(|id| self.parsers.get(id))
    }

    /// All operator tokens in iteration order (input of the lexer's operator set).
    pub fn operator_tokens(&self) -> Vec<String> {
        self.iter()
            .flat_map(ExpressionParser::operator_tokens)
            .collect()
    }

    /// `getPrecedenceChanges()`: for each parser, the parsers whose precedence
    /// change moves them across it.
    pub fn precedence_changes(&self) -> &[(ParserId, Vec<ParserId>)] {
        self.precedence_changes.get_or_init(|| {
            let ids = self.ids();
            let mut changes: Vec<(ParserId, Vec<ParserId>)> = Vec::new();
            for &ep in &ids {
                let Some(parser) = self.parsers.get(ep) else {
                    continue;
                };
                let Some(change) = parser.precedence_change() else {
                    continue;
                };
                let min = change.new_precedence.min(parser.precedence());
                let max = change.new_precedence.max(parser.precedence());
                for &e in &ids {
                    let Some(other) = self.parsers.get(e) else {
                        continue;
                    };
                    if other.precedence() > min && other.precedence() < max {
                        match changes.iter_mut().find(|(k, _)| *k == e) {
                            Some(slot) => slot.1.push(ep),
                            None => changes.push((e, vec![ep])),
                        }
                    }
                }
            }
            changes
        })
    }
}
