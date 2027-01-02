//! The character scanner behind the time-string parser.

use super::ParseError;

pub(super) struct Scanner<'a> {
    pub(super) input: &'a str,
    pub(super) pos: usize,
}

impl<'a> Scanner<'a> {
    pub(super) fn peek(&self) -> Option<char> {
        self.input.get(self.pos..)?.chars().next()
    }

    pub(super) fn at(&self, offset: usize) -> Option<char> {
        self.input.get(self.pos..)?.chars().nth(offset)
    }

    pub(super) fn skip_space(&mut self) {
        while let Some(c) = self.peek().filter(|c| c.is_whitespace() || *c == ',') {
            self.pos += c.len_utf8();
        }
    }

    pub(super) fn digits(&mut self) -> Option<(i64, usize)> {
        let start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let len = self.pos - start;
        self.input[start..self.pos].parse().ok().map(|n| (n, len))
    }

    pub(super) fn word(&mut self) -> &'a str {
        let start = self.pos;
        while self.peek().is_some_and(|c| {
            c.is_alphabetic()
                || c == '/'
                || c == '_'
                || (c == '-' && self.pos > start && self.at(1).is_some_and(|n| n.is_alphabetic()))
                || c == 'µ'
        }) {
            if let Some(c) = self.peek() {
                self.pos += c.len_utf8();
            }
        }
        &self.input[start..self.pos]
    }

    pub(super) fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += c.len_utf8();
            true
        } else {
            false
        }
    }

    pub(super) fn slice(&self, start: usize, end: usize) -> &'a str {
        &self.input[start..end]
    }

    pub(super) fn error(&self, at: usize) -> ParseError {
        let ch = self
            .input
            .get(at..)
            .and_then(|s| s.chars().next())
            .unwrap_or('\0');
        ParseError {
            position: self.input[..at].chars().count(),
            ch,
            message: if ch.is_alphabetic() {
                "The timezone could not be found in the database"
            } else {
                "Unexpected character"
            },
        }
    }

    pub(super) fn fail<T>(&self, at: usize) -> Result<T, ParseError> {
        Err(self.error(at))
    }
}
