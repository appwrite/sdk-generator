//! The backtracking executor: an explicit stack, a step budget and no recursion except for
//! lookarounds and atomic groups (bounded by the pattern's nesting).

use super::ast::{Assertion, Class, Item};
use super::compile::{Inst, Program};
use super::uni;

const UNSET: usize = usize::MAX;
/// Frames on the backtrack stack after which the match gives up as exhausted.
const MAX_FRAMES: usize = 8_000_000;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Limit;

#[derive(Clone, Copy)]
enum Frame {
    Branch(u32, usize),
    Restore(u32, usize),
}

struct Vm<'a> {
    prog: &'a Program,
    subject: &'a str,
    regs: Vec<usize>,
    stack: Vec<Frame>,
    steps: usize,
    limit: usize,
}

pub(super) fn is_match(prog: &Program, subject: &str, limit: usize) -> Result<bool, Limit> {
    let mut vm = Vm {
        prog,
        subject,
        regs: vec![UNSET; prog.regs],
        stack: Vec::new(),
        steps: 0,
        limit,
    };
    let mut start = 0;
    loop {
        if let Some(c) = prog.first {
            match subject.get(start..).and_then(|s| s.find(c)) {
                Some(off) => start += off,
                None => return Ok(false),
            }
        }
        if vm.exec(0, start)?.is_some() {
            return Ok(true);
        }
        if prog.anchored {
            return Ok(false);
        }
        match subject.get(start..).and_then(|s| s.chars().next()) {
            Some(c) => start += c.len_utf8(),
            None => return Ok(false),
        }
    }
}

fn item_has(item: &Item, c: char) -> bool {
    match item {
        Item::Range(a, b) => *a <= c && c <= *b,
        Item::Kind(k, neg) => uni::has(*k, c) != *neg,
        Item::Ranges(rs, neg) => rs.iter().any(|(a, b)| *a <= c && c <= *b) != *neg,
    }
}

fn class_has(class: &Class, c: char) -> bool {
    let hit = |c: char| class.items.iter().any(|i| item_has(i, c));
    let found = hit(c) || (class.icase && (hit(uni::lower1(c)) || hit(uni::upper1(c))));
    found != class.negated
}

impl Vm<'_> {
    fn char_at(&self, pos: usize) -> Option<char> {
        self.subject.get(pos..)?.chars().next()
    }

    fn char_before(&self, pos: usize) -> Option<char> {
        self.subject.get(..pos)?.chars().next_back()
    }

    fn assertion(&self, a: Assertion, pos: usize) -> bool {
        let len = self.subject.len();
        match a {
            Assertion::TextStart => pos == 0,
            Assertion::TextEnd => pos == len,
            Assertion::TextEndNl => pos == len || (pos + 1 == len && self.subject.ends_with('\n')),
            Assertion::LineStart => pos == 0 || self.char_before(pos) == Some('\n'),
            Assertion::LineEnd => pos == len || self.char_at(pos) == Some('\n'),
            Assertion::WordBoundary | Assertion::NotWordBoundary => {
                let before = self.char_before(pos).is_some_and(uni::is_word);
                let after = self.char_at(pos).is_some_and(uni::is_word);
                (before != after) == (a == Assertion::WordBoundary)
            }
        }
    }

    fn set(&mut self, reg: u32, value: usize) {
        if let Some(slot) = self.regs.get_mut(reg as usize) {
            self.stack.push(Frame::Restore(reg, *slot));
            *slot = value;
        }
    }

    fn reg(&self, reg: u32) -> usize {
        self.regs.get(reg as usize).copied().unwrap_or(UNSET)
    }

    fn backtrack(&mut self, base: usize) -> Result<Option<(usize, usize)>, Limit> {
        while self.stack.len() > base {
            match self.stack.pop() {
                Some(Frame::Restore(r, old)) => {
                    if let Some(slot) = self.regs.get_mut(r as usize) {
                        *slot = old;
                    }
                }
                Some(Frame::Branch(pc, pos)) => {
                    self.steps += 1;
                    if self.steps > self.limit {
                        return Err(Limit);
                    }
                    return Ok(Some((pc as usize, pos)));
                }
                None => break,
            }
        }
        Ok(None)
    }

    /// Drops the choice points above `base` but keeps the register undo records.
    fn keep_registers(&mut self, base: usize) {
        let mut w = base;
        for r in base..self.stack.len() {
            if let Some(f @ Frame::Restore(..)) = self.stack.get(r).copied()
                && let Some(slot) = self.stack.get_mut(w)
            {
                *slot = f;
                w += 1;
            }
        }
        self.stack.truncate(w);
    }

    fn unwind(&mut self, base: usize) {
        while self.stack.len() > base {
            if let Some(Frame::Restore(r, old)) = self.stack.pop()
                && let Some(slot) = self.regs.get_mut(r as usize)
            {
                *slot = old;
            }
        }
    }

    fn back(&self, mut pos: usize, n: u32) -> Option<usize> {
        for _ in 0..n {
            pos -= self.char_before(pos)?.len_utf8();
        }
        Some(pos)
    }

    fn backref(&self, group: u32, icase: bool, pos: usize) -> Option<usize> {
        let (s, e) = (self.reg(2 * group), self.reg(2 * group + 1));
        if s == UNSET || e == UNSET || s > e {
            return None;
        }
        let text = self.subject.get(s..e)?;
        let rest = self.subject.get(pos..)?;
        if !icase {
            return rest.starts_with(text).then_some(pos + text.len());
        }
        let mut at = pos;
        let mut it = rest.chars();
        for want in text.chars() {
            let got = it.next()?;
            if uni::canon(got) != uni::canon(want) {
                return None;
            }
            at += got.len_utf8();
        }
        Some(at)
    }

    /// Runs from `pc`; on success returns the end position and leaves the stack above the
    /// entry height for the caller to prune.
    fn exec(&mut self, mut pc: usize, mut pos: usize) -> Result<Option<usize>, Limit> {
        let base = self.stack.len();
        loop {
            let Some(inst) = self.prog.insts.get(pc).copied() else {
                return Ok(None);
            };
            let mut next = pc + 1;
            let ok = match inst {
                Inst::Match => return Ok(Some(pos)),
                Inst::Char(c) => self.char_at(pos).is_some_and(|x| {
                    pos += c.len_utf8() * usize::from(x == c);
                    x == c
                }),
                Inst::CharI(k) => self.char_at(pos).is_some_and(|x| {
                    let hit = uni::canon(x) == k;
                    pos += x.len_utf8() * usize::from(hit);
                    hit
                }),
                Inst::Any => self.char_at(pos).is_some_and(|x| {
                    pos += x.len_utf8();
                    true
                }),
                Inst::AnyNoNl => self.char_at(pos).is_some_and(|x| {
                    pos += x.len_utf8() * usize::from(x != '\n');
                    x != '\n'
                }),
                Inst::Class(i) => match (self.char_at(pos), self.prog.classes.get(i as usize)) {
                    (Some(x), Some(cl)) if class_has(cl, x) => {
                        pos += x.len_utf8();
                        true
                    }
                    _ => false,
                },
                Inst::Assert(a) => self.assertion(a, pos),
                Inst::Split(first, other) => {
                    if self.stack.len() > MAX_FRAMES {
                        return Err(Limit);
                    }
                    self.stack.push(Frame::Branch(other, pos));
                    next = first as usize;
                    true
                }
                Inst::Jmp(t) => {
                    next = t as usize;
                    true
                }
                Inst::Save(r) => {
                    self.set(r, pos);
                    true
                }
                Inst::Backref(g, icase) => match self.backref(g, icase, pos) {
                    Some(p) => {
                        pos = p;
                        true
                    }
                    None => false,
                },
                Inst::LoopCheck(r, exit) => {
                    if self.reg(r) == pos {
                        next = exit as usize;
                    }
                    true
                }
                Inst::Look { negate, end } => {
                    let mark = self.stack.len();
                    let found = self.exec(pc + 1, pos)?.is_some();
                    if found {
                        if negate {
                            self.unwind(mark);
                        } else {
                            self.keep_registers(mark);
                        }
                    }
                    next = end as usize;
                    found != negate
                }
                Inst::Atomic { end } => {
                    let mark = self.stack.len();
                    match self.exec(pc + 1, pos)? {
                        Some(p) => {
                            self.keep_registers(mark);
                            pos = p;
                            next = end as usize;
                            true
                        }
                        None => false,
                    }
                }
                Inst::Back(n) => match self.back(pos, n) {
                    Some(p) => {
                        pos = p;
                        true
                    }
                    None => false,
                },
                Inst::AtPos(r) => self.reg(r) == pos,
                Inst::Fail => false,
            };
            if ok {
                pc = next;
            } else {
                match self.backtrack(base)? {
                    Some((p, s)) => {
                        pc = p;
                        pos = s;
                    }
                    None => return Ok(None),
                }
            }
        }
    }
}
