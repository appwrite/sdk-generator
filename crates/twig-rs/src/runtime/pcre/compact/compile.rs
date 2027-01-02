//! [`Node`] tree to a backtracking program.

use super::ast::{Assertion, Class, Node, RepKind};
use super::parser::Fail;
use super::uni;

/// One instruction. `Split(a, b)` tries `a` first and resumes at `b` on failure.
#[derive(Clone, Copy, Debug)]
pub(super) enum Inst {
    Char(char),
    /// Case-insensitive: compares [`uni::canon`] of the subject character.
    CharI(char),
    Any,
    AnyNoNl,
    Class(u32),
    Assert(Assertion),
    Split(u32, u32),
    Jmp(u32),
    Save(u32),
    Backref(u32, bool),
    /// Fails an empty loop iteration out of the loop: `(register, exit)`.
    LoopCheck(u32, u32),
    Look {
        negate: bool,
        end: u32,
    },
    Atomic {
        end: u32,
    },
    Back(u32),
    AtPos(u32),
    Fail,
    Match,
}

pub(super) struct Program {
    pub insts: Vec<Inst>,
    pub classes: Vec<Class>,
    pub regs: usize,
    pub anchored: bool,
    pub first: Option<char>,
}

const MAX_INSTS: usize = 200_000;

struct Compiler {
    insts: Vec<Inst>,
    classes: Vec<Class>,
    regs: usize,
}

pub(super) fn compile(node: &Node, groups: usize) -> Result<Program, Fail> {
    let mut c = Compiler {
        insts: Vec::new(),
        classes: Vec::new(),
        regs: 2 * (groups + 1),
    };
    c.node(node)?;
    c.emit(Inst::Match)?;
    let (anchored, first) = match lead(node) {
        Some(Node::Assert(Assertion::TextStart)) => (true, None),
        Some(Node::Char(ch, false)) => (false, Some(*ch)),
        _ => (false, None),
    };
    Ok(Program {
        insts: c.insts,
        classes: c.classes,
        regs: c.regs,
        anchored,
        first,
    })
}

fn lead(node: &Node) -> Option<&Node> {
    match node {
        Node::Cat(v) => lead(v.first()?),
        Node::Group(n, _) => lead(n),
        n @ (Node::Assert(_) | Node::Char(..)) => Some(n),
        _ => None,
    }
}

impl Compiler {
    fn emit(&mut self, i: Inst) -> Result<usize, Fail> {
        if self.insts.len() >= MAX_INSTS {
            return Err(Fail::Invalid("regular expression is too large".into()));
        }
        self.insts.push(i);
        Ok(self.insts.len() - 1)
    }

    fn here(&self) -> u32 {
        self.insts.len() as u32
    }

    fn reg(&mut self) -> u32 {
        self.regs += 1;
        (self.regs - 1) as u32
    }

    fn patch(&mut self, at: usize, f: impl FnOnce(u32) -> Inst) {
        let target = self.here();
        if let Some(slot) = self.insts.get_mut(at) {
            *slot = f(target);
        }
    }

    fn node(&mut self, n: &Node) -> Result<(), Fail> {
        match n {
            Node::Empty => {}
            Node::Char(c, icase) => {
                let key = uni::canon(*c);
                let cased = key != *c || uni::upper1(*c) != *c;
                self.emit(if *icase && cased {
                    Inst::CharI(key)
                } else {
                    Inst::Char(*c)
                })?;
            }
            Node::Any(dotall) => {
                self.emit(if *dotall { Inst::Any } else { Inst::AnyNoNl })?;
            }
            Node::Class(c) => {
                self.classes.push(c.clone());
                self.emit(Inst::Class((self.classes.len() - 1) as u32))?;
            }
            Node::Assert(a) => {
                self.emit(Inst::Assert(*a))?;
            }
            Node::Cat(v) => {
                for x in v {
                    self.node(x)?;
                }
            }
            Node::Alt(v) => self.alternation(v, |s, x| s.node(x))?,
            Node::Group(inner, Some(i)) => {
                self.emit(Inst::Save(2 * *i as u32))?;
                self.node(inner)?;
                self.emit(Inst::Save(2 * *i as u32 + 1))?;
            }
            Node::Group(inner, None) => self.node(inner)?,
            Node::Repeat {
                node,
                min,
                max,
                kind,
            } => self.repeat(node, *min, *max, *kind)?,
            Node::Look {
                node,
                behind,
                negate,
            } => self.look(node, *behind, *negate)?,
            Node::Atomic(inner) => self.atomic(|s| s.node(inner))?,
            Node::Backref(i, icase) => {
                self.emit(Inst::Backref(*i as u32, *icase))?;
            }
            Node::Fail => {
                self.emit(Inst::Fail)?;
            }
        }
        Ok(())
    }

    fn alternation<T>(
        &mut self,
        branches: &[T],
        mut body: impl FnMut(&mut Self, &T) -> Result<(), Fail>,
    ) -> Result<(), Fail> {
        let mut jumps = Vec::new();
        for (i, b) in branches.iter().enumerate() {
            let last = i + 1 == branches.len();
            let split = if last {
                None
            } else {
                Some(self.emit(Inst::Split(0, 0))?)
            };
            body(self, b)?;
            if let Some(split) = split {
                jumps.push(self.emit(Inst::Jmp(0))?);
                self.patch(split, |next| Inst::Split(split as u32 + 1, next));
            }
        }
        for j in jumps {
            self.patch(j, Inst::Jmp);
        }
        Ok(())
    }

    fn atomic(&mut self, body: impl FnOnce(&mut Self) -> Result<(), Fail>) -> Result<(), Fail> {
        let at = self.emit(Inst::Atomic { end: 0 })?;
        body(self)?;
        self.emit(Inst::Match)?;
        self.patch(at, |end| Inst::Atomic { end });
        Ok(())
    }

    fn look(&mut self, inner: &Node, behind: bool, negate: bool) -> Result<(), Fail> {
        let at = self.emit(Inst::Look { negate, end: 0 })?;
        if behind {
            let origin = self.reg();
            self.emit(Inst::Save(origin))?;
            let branches: Vec<&Node> = match inner {
                Node::Alt(v) => v.iter().collect(),
                other => vec![other],
            };
            self.alternation(&branches, |s, b| {
                let len = b
                    .fixed_len()
                    .map_err(|_| Fail::Invalid("Regular expression is too large.".into()))?;
                let len = len.ok_or_else(|| {
                    Fail::Invalid("lookbehind assertion is not fixed length".into())
                })?;
                let len = u32::try_from(len)
                    .map_err(|_| Fail::Invalid("Regular expression is too large.".into()))?;
                s.emit(Inst::Back(len))?;
                s.node(b)?;
                s.emit(Inst::AtPos(origin))?;
                Ok(())
            })?;
        } else {
            self.node(inner)?;
        }
        self.emit(Inst::Match)?;
        self.patch(at, |end| Inst::Look { negate, end });
        Ok(())
    }

    fn repeat(
        &mut self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        kind: RepKind,
    ) -> Result<(), Fail> {
        if kind == RepKind::Possessive {
            return self.atomic(|s| s.repeat(node, min, max, RepKind::Greedy));
        }
        let lazy = kind == RepKind::Lazy;
        let split = |first: u32, end: u32| {
            if lazy {
                Inst::Split(end, first)
            } else {
                Inst::Split(first, end)
            }
        };
        for _ in 0..min {
            self.node(node)?;
        }
        match max {
            None => {
                let top = self.emit(Inst::Split(0, 0))?;
                let guard = (node.min_len() == 0).then(|| self.reg());
                if let Some(r) = guard {
                    self.emit(Inst::Save(r))?;
                }
                self.node(node)?;
                let check = match guard {
                    Some(r) => Some(self.emit(Inst::LoopCheck(r, 0))?),
                    None => None,
                };
                self.emit(Inst::Jmp(top as u32))?;
                self.patch(top, |end| split(top as u32 + 1, end));
                if let (Some(c), Some(r)) = (check, guard) {
                    self.patch(c, |end| Inst::LoopCheck(r, end));
                }
            }
            Some(m) => {
                let mut splits = Vec::new();
                for _ in min..m {
                    splits.push(self.emit(Inst::Split(0, 0))?);
                    self.node(node)?;
                }
                for s in splits {
                    self.patch(s, |end| split(s as u32 + 1, end));
                }
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_overflowing_lookbehind_length() {
        let parsed = super::super::parser::parse(
            "(?<=(?:(?:(?:(?:a{65535}){65535}){65535}){65535}){65535})b",
            "",
        )
        .expect("pattern parses");
        let error = compile(&parsed.node, parsed.groups)
            .err()
            .expect("oversized lookbehind is rejected");
        assert!(
            matches!(error, Fail::Invalid(message) if message == "Regular expression is too large.")
        );
    }
}
