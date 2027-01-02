//! Strings: quoted literals, double-quoted strings with interpolation
//! (`lexString()` and `lexInterpolation()`).

use super::states::{Bracket, Run, State, normalize_newlines};
use crate::error::Error;
use crate::token::{TokenType, TokenValue};

impl Run<'_> {
    /// `REGEX_STRING`: end offset of a complete quoted literal; double-quoted
    /// strings containing `#` are left to the string state.
    pub(super) fn match_simple_string(&self) -> Option<usize> {
        let quote = *self.bytes.get(self.cursor)?;
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        let mut p = self.cursor + 1;
        loop {
            match *self.bytes.get(p)? {
                b'\\' => {
                    self.bytes.get(p + 1)?;
                    p += 2;
                }
                b'#' if quote == b'"' => return None,
                b if b == quote => return Some(p + 1),
                _ => p += 1,
            }
        }
    }

    pub(super) fn lex_simple_string(&mut self, end: usize) {
        let quote = self.bytes[self.cursor];
        let content = normalize_newlines(self.slice(self.cursor + 1, end - 1));
        let value = self.stripcslashes(&content, quote);
        self.push_token(TokenType::String, TokenValue::Str(value), None, None);
        self.advance_to(end);
    }

    /// `REGEX_DQ_STRING_PART`: text up to the closing quote or the next `#{`.
    fn dq_part_end(&self) -> usize {
        let mut p = self.cursor;
        while let Some(&b) = self.bytes.get(p) {
            match b {
                b'"' => break,
                b'\\' if p + 1 < self.end => p += 2,
                b'\\' => break,
                b'#' if self.bytes.get(p + 1) == Some(&b'{') => break,
                _ => p += 1,
            }
        }
        p.min(self.end)
    }

    pub(super) fn lex_string(&mut self) -> Result<(), Error> {
        if let Some(len) = self.match_interpolation_start(self.cursor) {
            self.brackets.push((Bracket::Interpolation, self.line));
            self.push_empty(TokenType::InterpolationStart);
            self.advance_by(len);
            self.push_state(State::Interpolation);
            return Ok(());
        }
        let part_end = self.dq_part_end();
        if part_end > self.cursor {
            let text = normalize_newlines(self.slice(self.cursor, part_end));
            let value = self.stripcslashes(&text, b'"');
            self.push_token(TokenType::String, TokenValue::Str(value), None, None);
            self.advance_to(part_end);
        } else if self.bytes.get(self.cursor) == Some(&b'"') {
            self.brackets.pop();
            self.pop_state();
            self.advance_by(1);
        } else {
            return Err(self.unexpected_character());
        }
        Ok(())
    }

    pub(super) fn lex_interpolation(&mut self) -> Result<(), Error> {
        if matches!(self.brackets.last(), Some((Bracket::Interpolation, _)))
            && let Some(len) = self.match_interpolation_end(self.cursor)
        {
            self.brackets.pop();
            self.push_closing_token(TokenType::InterpolationEnd, self.cursor, len);
            self.pop_state();
            Ok(())
        } else {
            self.lex_expression()
        }
    }
}
