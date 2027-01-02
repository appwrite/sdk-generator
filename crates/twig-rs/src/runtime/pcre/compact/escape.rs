//! Backslash escapes outside character classes.

use super::ast::{Assertion, Class, Item, Kind, Node};
use super::parser::{Fail, Parser};

impl Parser {
    pub(super) fn escape(&mut self) -> Result<Node, Fail> {
        let at = self.pos;
        let Some(c) = self.next() else {
            return Err(Fail::Syntax("\\ at end of pattern".into(), at));
        };
        let kind = |k, neg| {
            Node::Class(Class {
                items: vec![Item::Kind(k, neg)],
                negated: false,
                icase: false,
            })
        };
        Ok(match c {
            'd' | 'D' => kind(Kind::Digit, c == 'D'),
            'w' | 'W' => kind(Kind::Word, c == 'W'),
            's' | 'S' => kind(Kind::Space, c == 'S'),
            'h' | 'H' => kind(Kind::HSpace, c == 'H'),
            'v' | 'V' => kind(Kind::VSpace, c == 'V'),
            'N' => Node::Any(false),
            'b' => Node::Assert(Assertion::WordBoundary),
            'B' => Node::Assert(Assertion::NotWordBoundary),
            'A' => Node::Assert(Assertion::TextStart),
            'z' => Node::Assert(Assertion::TextEnd),
            'Z' => Node::Assert(Assertion::TextEndNl),
            'G' | 'K' | 'R' | 'X' | 'C' => {
                return Err(Fail::Unsupported(format!("PCRE escape \\{c}")));
            }
            'p' | 'P' => {
                let (k, neg) = super::class::property(self, c == 'P')?;
                kind(k, neg)
            }
            'k' => {
                let close = match self.next() {
                    Some('<') => '>',
                    Some('\'') => '\'',
                    Some('{') => '}',
                    _ => {
                        return Err(self.syntax(
                            "\\k is not followed by a braced, angle-bracketed, or quoted name",
                        ));
                    }
                };
                let mut name = String::new();
                loop {
                    match self.next() {
                        Some(x) if x == close => break,
                        Some(x) => name.push(x),
                        None => return Err(self.syntax("syntax error in subpattern name")),
                    }
                }
                let n = self.names.iter().find(|(k, _)| *k == name).map(|(_, n)| *n);
                match n {
                    Some(n) => Node::Backref(n, self.flags.i),
                    None => {
                        return Err(Fail::Syntax(
                            "reference to non-existent subpattern".into(),
                            at,
                        ));
                    }
                }
            }
            'g' => self.g_reference(at)?,
            '1'..='9' => {
                self.pos -= 1;
                let digits = self.pos;
                let n = self.number().unwrap_or(0) as usize;
                if n >= 10 && n > self.groups && c <= '7' {
                    // `\103` is an octal escape when there are not that many groups.
                    self.pos = digits + 1;
                    Node::Char(self.char_escape(c)?, self.flags.i)
                } else {
                    self.max_ref = self.max_ref.max((n, at));
                    Node::Backref(n, self.flags.i)
                }
            }
            _ => Node::Char(self.char_escape(c)?, self.flags.i),
        })
    }

    fn g_reference(&mut self, at: usize) -> Result<Node, Fail> {
        let braced = self.eat('{');
        let relative = self.eat('-');
        let digits_start = self.pos;
        let n = self.number();
        let n = match n {
            Some(n) => n as usize,
            None if braced => {
                let mut name = String::new();
                self.pos = digits_start;
                loop {
                    match self.next() {
                        Some('}') => break,
                        Some(c) => name.push(c),
                        None => return Err(self.syntax("missing closing brace")),
                    }
                }
                let found = self.names.iter().find(|(k, _)| *k == name).map(|(_, n)| *n);
                return found
                    .map(|n| Node::Backref(n, self.flags.i))
                    .ok_or(Fail::Syntax(
                        "reference to non-existent subpattern".into(),
                        at,
                    ));
            }
            None => return Err(self.syntax("a numbered reference must not be zero")),
        };
        if braced && !self.eat('}') {
            return Err(self.syntax("missing closing brace"));
        }
        let n = if relative {
            match (self.groups + 1).checked_sub(n) {
                Some(v) if n > 0 && v > 0 => v,
                _ => {
                    return Err(Fail::Syntax(
                        "reference to non-existent subpattern".into(),
                        at,
                    ));
                }
            }
        } else {
            n
        };
        self.max_ref = self.max_ref.max((n, at));
        Ok(Node::Backref(n, self.flags.i))
    }

    pub(super) fn char_escape(&mut self, c: char) -> Result<char, Fail> {
        Ok(match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'f' => '\u{C}',
            'e' => '\u{1B}',
            'a' => '\u{7}',
            'x' => self.hex_escape()?,
            'c' => match self.next() {
                Some(x) if x.is_ascii() => char::from(x.to_ascii_uppercase() as u8 ^ 0x40),
                _ => return Err(self.syntax("\\c must be followed by a printable ASCII character")),
            },
            '0'..='7' => {
                let mut v = c.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match self.peek().and_then(|d| d.to_digit(8)) {
                        Some(d) => {
                            v = v * 8 + d;
                            self.pos += 1;
                        }
                        None => break,
                    }
                }
                char::from_u32(v).unwrap_or('\0')
            }
            c if c.is_ascii_alphanumeric() => {
                return Err(self.syntax("unrecognized character follows \\"));
            }
            c => c,
        })
    }

    fn hex_escape(&mut self) -> Result<char, Fail> {
        let mut v: u32 = 0;
        if self.eat('{') {
            loop {
                match self.next() {
                    Some('}') => break,
                    Some(d) if d.is_ascii_hexdigit() => {
                        v = v
                            .saturating_mul(16)
                            .saturating_add(d.to_digit(16).unwrap_or(0));
                    }
                    _ => {
                        return Err(
                            self.syntax("non-hex character in \\x{} (closing brace missing?)")
                        );
                    }
                }
            }
        } else {
            for _ in 0..2 {
                match self.peek().and_then(|d| d.to_digit(16)) {
                    Some(d) => {
                        v = v * 16 + d;
                        self.pos += 1;
                    }
                    None => break,
                }
            }
        }
        char::from_u32(v)
            .ok_or_else(|| self.syntax("character code point value in \\x{} or \\o{} is too large"))
    }
}
