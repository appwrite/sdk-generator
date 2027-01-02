//! Syntax tree of a PCRE pattern.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Assertion {
    /// `^` with `m`: start of text or after `\n`.
    LineStart,
    /// `$` with `m`: end of text or before `\n`.
    LineEnd,
    TextStart,
    TextEnd,
    /// `\Z`: end of text, or before a final `\n`.
    TextEndNl,
    WordBoundary,
    NotWordBoundary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RepKind {
    Greedy,
    Lazy,
    Possessive,
}

/// Character properties usable in classes (`\d`, `\p{L}`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Digit,
    Word,
    Space,
    HSpace,
    VSpace,
    Letter,
    Upper,
    Lower,
    Number,
    Han,
}

#[derive(Clone, Debug)]
pub(super) enum Item {
    Range(char, char),
    Kind(Kind, bool),
    Ranges(&'static [(char, char)], bool),
}

#[derive(Clone, Debug)]
pub(super) struct Class {
    pub items: Vec<Item>,
    pub negated: bool,
    pub icase: bool,
}

#[derive(Clone, Debug)]
pub(super) enum Node {
    Empty,
    /// A literal; the flag is case-insensitivity.
    Char(char, bool),
    /// `.`; the flag is dot-all.
    Any(bool),
    Class(Class),
    Assert(Assertion),
    Cat(Vec<Node>),
    Alt(Vec<Node>),
    Group(Box<Node>, Option<usize>),
    Repeat {
        node: Box<Node>,
        min: u32,
        max: Option<u32>,
        kind: RepKind,
    },
    Look {
        node: Box<Node>,
        behind: bool,
        negate: bool,
    },
    Atomic(Box<Node>),
    /// A backreference; the flag is case-insensitivity.
    Backref(usize, bool),
    Fail,
}

impl Node {
    pub(super) fn min_len(&self) -> usize {
        match self {
            Node::Char(..) | Node::Any(_) | Node::Class(_) | Node::Fail => 1,
            Node::Empty | Node::Assert(_) | Node::Look { .. } | Node::Backref(..) => 0,
            Node::Cat(v) => v.iter().map(Node::min_len).sum(),
            Node::Alt(v) => v.iter().map(Node::min_len).min().unwrap_or(0),
            Node::Group(n, _) | Node::Atomic(n) => n.min_len(),
            Node::Repeat { node, min, .. } => node.min_len().saturating_mul(*min as usize),
        }
    }

    /// The exact length in characters, when it is the same for every match.
    pub(super) fn fixed_len(&self) -> Result<Option<usize>, ()> {
        match self {
            Node::Char(..) | Node::Any(_) | Node::Class(_) => Ok(Some(1)),
            Node::Empty | Node::Assert(_) | Node::Look { .. } | Node::Fail => Ok(Some(0)),
            Node::Backref(..) => Ok(None),
            Node::Cat(v) => {
                let mut len = 0usize;
                for node in v {
                    let Some(node_len) = node.fixed_len()? else {
                        return Ok(None);
                    };
                    len = len.checked_add(node_len).ok_or(())?;
                }
                Ok(Some(len))
            }
            Node::Alt(v) => {
                let Some(first) = v.first() else {
                    return Ok(None);
                };
                let Some(first_len) = first.fixed_len()? else {
                    return Ok(None);
                };
                for node in v.iter().skip(1) {
                    if node.fixed_len()? != Some(first_len) {
                        return Ok(None);
                    }
                }
                Ok(Some(first_len))
            }
            Node::Group(node, _) | Node::Atomic(node) => node.fixed_len(),
            Node::Repeat { node, min, max, .. } => {
                if Some(*min) != *max {
                    return Ok(None);
                }
                let Some(len) = node.fixed_len()? else {
                    return Ok(None);
                };
                Ok(Some(len.checked_mul(*min as usize).ok_or(())?))
            }
        }
    }
}
