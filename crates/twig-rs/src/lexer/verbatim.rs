//! `{% verbatim %}` raw data and the `{% line N %}` directive.

use super::starts::Trim;
use super::states::{Run, normalize_newlines};
use super::whitespace::{Plain, rtrim, rtrim_line};
use crate::error::Error;
use crate::token::{TokenType, TokenValue};

impl Run<'_> {
    /// `lex_block_raw`: `\s*verbatim\s*` followed by a block end (no line break swallowed).
    pub(super) fn match_verbatim_open(&self, pos: usize) -> Option<usize> {
        let mut p = pos + self.count_space(pos);
        if !self.bytes.get(p..)?.starts_with(b"verbatim") {
            return None;
        }
        p += "verbatim".len();
        p += self.count_space(p);
        let end = &self.lexer.options.tag_block.1;
        self.match_tag_end(p, end, false, Plain::Nothing)
            .map(|n| p + n - pos)
    }

    /// `lex_block_line`: `\s*line\s+(\d+)\s*%}`; returns the match length and the line number.
    pub(super) fn match_line_directive(&self, pos: usize) -> Option<(usize, usize)> {
        let mut p = pos + self.count_space(pos);
        if !self.bytes.get(p..)?.starts_with(b"line") {
            return None;
        }
        p += "line".len();
        let ws = self.count_space(p);
        if ws == 0 {
            return None;
        }
        p += ws;
        let digits = self
            .bytes
            .get(p..)?
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
        if digits == 0 {
            return None;
        }
        // `(int)$digits` saturates at PHP_INT_MAX
        let number = self.slice(p, p + digits).parse::<i64>().unwrap_or(i64::MAX) as usize;
        p += digits;
        p += self.count_space(p);
        let end = self.lexer.options.tag_block.1.as_bytes();
        if end.is_empty() || !self.bytes.get(p..)?.starts_with(end) {
            return None;
        }
        Some((p + end.len() - pos, number))
    }

    /// `lex_raw_data`: `{%[-~]?\s*endverbatim\s*<block end>`; returns (position, length, trim).
    fn find_endverbatim(&self) -> Option<(usize, usize, Trim)> {
        let opts = &self.lexer.options;
        let open = opts.tag_block.0.as_str();
        let mut from = self.cursor;
        while let Some(rel) = self.code.get(from..)?.find(open) {
            let pos = from + rel;
            let mut p = pos + open.len();
            let mut trim = Trim::None;
            let rest = self.bytes.get(p..)?;
            if !opts.whitespace_trim.is_empty() && rest.starts_with(opts.whitespace_trim.as_bytes())
            {
                trim = Trim::Whitespace;
                p += opts.whitespace_trim.len();
            } else if !opts.whitespace_line_trim.is_empty()
                && rest.starts_with(opts.whitespace_line_trim.as_bytes())
            {
                trim = Trim::Line;
                p += opts.whitespace_line_trim.len();
            }
            p += self.count_space(p);
            if self.bytes.get(p..)?.starts_with(b"endverbatim") {
                p += "endverbatim".len();
                p += self.count_space(p);
                if let Some(n) = self.match_tag_end(p, &opts.tag_block.1, false, Plain::Nothing) {
                    return Some((pos, p + n - pos, trim));
                }
            }
            from = pos + open.chars().next().map_or(1, char::len_utf8);
        }
        None
    }

    pub(super) fn lex_raw_data(&mut self) -> Result<(), Error> {
        let Some((pos, len, trim)) = self.find_endverbatim() else {
            return Err(self.syntax_error(
                "Unexpected end of file: Unclosed \"verbatim\" block.".into(),
                self.line,
                None,
            ));
        };
        let offset = self.cursor;
        let raw = self.slice(offset, pos);
        self.advance_to(pos + len);
        let text = match trim {
            Trim::Whitespace => rtrim(raw),
            Trim::Line => rtrim_line(raw),
            Trim::None => raw,
        };
        // the token is pushed after the cursor moved: its line is the current one
        self.push_token(
            TokenType::Text,
            TokenValue::Str(normalize_newlines(text)),
            Some(offset),
            None,
        );
        Ok(())
    }
}
