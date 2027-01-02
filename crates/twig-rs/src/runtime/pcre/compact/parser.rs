//! PCRE pattern body to [`Node`] tree: groups, quantifiers, flags and escapes.
//! Character classes live in [`super::class`].

use super::ast::{Assertion, Node, RepKind};

#[derive(Debug)]
pub(super) enum Fail {
    Syntax(String, usize),
    Invalid(String),
    Unsupported(String),
}

pub(super) struct Parsed {
    pub node: Node,
    pub groups: usize,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Flags {
    pub i: bool,
    pub m: bool,
    pub s: bool,
    pub x: bool,
}

const MAX_NESTING: usize = 200;
const MAX_REPEAT: u32 = 65_535;

pub(super) struct Parser {
    pub(super) chars: Vec<char>,
    pub(super) pos: usize,
    pub(super) flags: Flags,
    pub(super) groups: usize,
    pub(super) names: Vec<(String, usize)>,
    pub(super) max_ref: (usize, usize),
    depth: usize,
}

pub(super) fn parse(body: &str, flag_letters: &str) -> Result<Parsed, Fail> {
    let mut flags = Flags::default();
    for f in flag_letters.chars() {
        set_flag(&mut flags, f, true);
    }
    let mut p = Parser {
        chars: unquote(body),
        pos: 0,
        flags,
        groups: 0,
        names: Vec::new(),
        max_ref: (0, 0),
        depth: 0,
    };
    let node = p.alt()?;
    if p.pos < p.chars.len() {
        return Err(Fail::Syntax("unmatched closing parenthesis".into(), p.pos));
    }
    if p.max_ref.0 > p.groups {
        return Err(Fail::Syntax(
            "reference to non-existent subpattern".into(),
            p.max_ref.1,
        ));
    }
    Ok(Parsed {
        node,
        groups: p.groups,
    })
}

fn set_flag(flags: &mut Flags, f: char, on: bool) -> bool {
    match f {
        'i' => flags.i = on,
        'm' => flags.m = on,
        's' => flags.s = on,
        'x' => flags.x = on,
        _ => return false,
    }
    true
}

/// Rewrites `\Q...\E` runs into escaped literals so that quantifiers bind to one character.
fn unquote(body: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(body.len());
    let mut it = body.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.peek() {
            Some('Q') => {
                it.next();
                while let Some(q) = it.next() {
                    if q == '\\' && it.peek() == Some(&'E') {
                        it.next();
                        break;
                    }
                    if !q.is_ascii_alphanumeric() {
                        out.push('\\');
                    }
                    out.push(q);
                }
            }
            Some(&n) => {
                it.next();
                out.push('\\');
                out.push(n);
            }
            None => out.push('\\'),
        }
    }
    out
}

impl Parser {
    pub(super) fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    pub(super) fn next(&mut self) -> Option<char> {
        let c = self.peek();
        self.pos += usize::from(c.is_some());
        c
    }

    pub(super) fn eat(&mut self, c: char) -> bool {
        let hit = self.peek() == Some(c);
        self.pos += usize::from(hit);
        hit
    }

    pub(super) fn syntax(&self, msg: &str) -> Fail {
        Fail::Syntax(msg.to_owned(), self.pos)
    }

    fn skip_extended(&mut self) {
        while self.flags.x {
            match self.peek() {
                Some(c) if c.is_whitespace() => self.pos += 1,
                Some('#') => while !matches!(self.next(), None | Some('\n')) {},
                _ => break,
            }
        }
    }

    fn alt(&mut self) -> Result<Node, Fail> {
        let first = self.cat()?;
        if self.peek() != Some('|') {
            return Ok(first);
        }
        let mut branches = vec![first];
        while self.eat('|') {
            branches.push(self.cat()?);
        }
        Ok(Node::Alt(branches))
    }

    fn cat(&mut self) -> Result<Node, Fail> {
        let mut items = Vec::new();
        loop {
            self.skip_extended();
            if matches!(self.peek(), None | Some('|' | ')')) {
                break;
            }
            if let Some(n) = self.item()? {
                items.push(n);
            }
        }
        Ok(match items.len() {
            0 => Node::Empty,
            1 => items.pop().unwrap_or(Node::Empty),
            _ => Node::Cat(items),
        })
    }

    fn item(&mut self) -> Result<Option<Node>, Fail> {
        let Some(atom) = self.atom()? else {
            return Ok(None);
        };
        self.skip_extended();
        let Some((min, max)) = self.quantifier()? else {
            return Ok(Some(atom));
        };
        let kind = if self.eat('?') {
            RepKind::Lazy
        } else if self.eat('+') {
            RepKind::Possessive
        } else {
            RepKind::Greedy
        };
        Ok(Some(Node::Repeat {
            node: Box::new(atom),
            min,
            max,
            kind,
        }))
    }

    fn quantifier(&mut self) -> Result<Option<(u32, Option<u32>)>, Fail> {
        match self.peek() {
            Some('*') => {
                self.pos += 1;
                Ok(Some((0, None)))
            }
            Some('+') => {
                self.pos += 1;
                Ok(Some((1, None)))
            }
            Some('?') => {
                self.pos += 1;
                Ok(Some((0, Some(1))))
            }
            Some('{') => self.braces(),
            _ => Ok(None),
        }
    }

    /// `{n}`, `{n,}` and `{n,m}`; anything else leaves the `{` to be read as a literal.
    fn braces(&mut self) -> Result<Option<(u32, Option<u32>)>, Fail> {
        let start = self.pos;
        self.pos += 1;
        let min = self.number();
        let parsed = match (min, self.peek()) {
            (Some(n), Some('}')) => Some((n, Some(n))),
            (Some(n), Some(',')) => {
                self.pos += 1;
                match (self.number(), self.peek()) {
                    (None, Some('}')) => Some((n, None)),
                    (Some(m), Some('}')) => Some((n, Some(m))),
                    _ => None,
                }
            }
            _ => None,
        };
        let Some((min, max)) = parsed else {
            self.pos = start;
            return Ok(None);
        };
        self.pos += 1;
        if min > MAX_REPEAT || max.is_some_and(|m| m > MAX_REPEAT) {
            return Err(self.syntax("number too big in {} quantifier"));
        }
        if max.is_some_and(|m| m < min) {
            return Err(self.syntax("numbers out of order in {} quantifier"));
        }
        Ok(Some((min, max)))
    }

    pub(super) fn number(&mut self) -> Option<u32> {
        let start = self.pos;
        let mut n: u32 = 0;
        while let Some(d) = self.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(d);
            self.pos += 1;
        }
        (self.pos > start).then_some(n)
    }

    fn atom(&mut self) -> Result<Option<Node>, Fail> {
        let at = self.pos;
        let Some(c) = self.next() else {
            return Ok(None);
        };
        Ok(Some(match c {
            '(' => return self.group(),
            '[' => super::class::parse_class(self)?,
            '.' => Node::Any(self.flags.s),
            '^' => Node::Assert(if self.flags.m {
                Assertion::LineStart
            } else {
                Assertion::TextStart
            }),
            '$' => Node::Assert(if self.flags.m {
                Assertion::LineEnd
            } else {
                Assertion::TextEnd
            }),
            '\\' => self.escape()?,
            '*' | '+' | '?' => {
                return Err(Fail::Syntax(
                    "quantifier does not follow a repeatable item".into(),
                    at,
                ));
            }
            c => Node::Char(c, self.flags.i),
        }))
    }

    fn group(&mut self) -> Result<Option<Node>, Fail> {
        if self.peek() == Some('*') {
            return self.verb().map(Some);
        }
        let saved = self.flags;
        let mut capture = None;
        let mut wrap: fn(Box<Node>) -> Node = |n| Node::Group(n, None);
        let mut look = None;
        if self.eat('?') {
            match self.next() {
                Some(':') => {}
                Some('=') => look = Some((false, false)),
                Some('!') => look = Some((false, true)),
                Some('>') => wrap = Node::Atomic,
                Some('#') => {
                    while !matches!(self.next(), None | Some(')')) {}
                    return Ok(None);
                }
                Some('<') if self.eat('=') => look = Some((true, false)),
                Some('<') if self.eat('!') => look = Some((true, true)),
                Some('<') => capture = Some(self.named('>')?),
                Some('\'') => capture = Some(self.named('\'')?),
                Some('P') if self.eat('<') => capture = Some(self.named('>')?),
                Some('i' | 'm' | 's' | 'x' | '-') => {
                    self.pos -= 1;
                    if !self.inline_flags()? {
                        return Ok(None);
                    }
                }
                Some(c) => {
                    return Err(Fail::Unsupported(format!("PCRE group syntax (?{c}")));
                }
                None => return Err(self.syntax("unrecognized character after (?")),
            }
        } else {
            self.groups += 1;
            capture = Some(self.groups);
        }
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(self.syntax("parentheses are too deeply nested"));
        }
        let inner = self.alt()?;
        self.depth -= 1;
        if !self.eat(')') {
            return Err(self.syntax("missing closing parenthesis"));
        }
        self.flags = saved;
        let inner = Box::new(inner);
        Ok(Some(match (look, capture) {
            (Some((behind, negate)), _) => Node::Look {
                node: inner,
                behind,
                negate,
            },
            (None, Some(n)) => Node::Group(inner, Some(n)),
            (None, None) => wrap(inner),
        }))
    }

    fn named(&mut self, close: char) -> Result<usize, Fail> {
        let mut name = String::new();
        loop {
            match self.next() {
                Some(c) if c == close => break,
                Some(c) if c.is_alphanumeric() || c == '_' => name.push(c),
                _ => return Err(self.syntax("syntax error in subpattern name")),
            }
        }
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(self.syntax("subpattern name expected"));
        }
        self.groups += 1;
        self.names.push((name, self.groups));
        Ok(self.groups)
    }

    fn inline_flags(&mut self) -> Result<bool, Fail> {
        let mut on = true;
        loop {
            match self.next() {
                Some('-') => on = false,
                Some(')') => return Ok(false),
                Some(':') => return Ok(true),
                Some(c) if set_flag(&mut self.flags, c, on) => {}
                Some(c) => return Err(Fail::Unsupported(format!("PCRE option (?{c}"))),
                None => return Err(self.syntax("missing closing parenthesis")),
            }
        }
    }

    /// `(*FAIL)`; every other verb is unsupported.
    fn verb(&mut self) -> Result<Node, Fail> {
        let mut verb = String::new();
        self.pos += 1;
        loop {
            match self.next() {
                Some(')') => break,
                Some(c) => verb.push(c),
                None => return Err(self.syntax("missing closing parenthesis")),
            }
        }
        if verb == "FAIL" || verb == "F" {
            return Ok(Node::Fail);
        }
        Err(Fail::Unsupported(format!("PCRE verb (*{verb})")))
    }
}
