//! The DATA state: template text and tag starts (`Lexer::lexData()`).

use super::starts::{StartKind, Trim};
use super::states::{Run, State, normalize_newlines};
use super::whitespace::{rtrim, rtrim_line};
use crate::error::Error;
use crate::token::{TokenType, TokenValue};

impl Run<'_> {
    pub(super) fn lex_data(&mut self) -> Result<(), Error> {
        let count = self.starts.len() as isize;
        if self.position == count - 1 {
            let text = self.slice(self.cursor, self.end);
            self.push_token(
                TokenType::Text,
                TokenValue::Str(normalize_newlines(text)),
                None,
                None,
            );
            self.advance_to(self.end);
            return Ok(());
        }

        self.position += 1;
        let mut start = self.starts[self.position as usize];
        while start.pos < self.cursor {
            if self.position == count - 1 {
                let text = self.slice(self.cursor, self.end);
                self.push_token(
                    TokenType::Text,
                    TokenValue::Str(normalize_newlines(text)),
                    None,
                    None,
                );
                self.advance_to(self.end);
                return Ok(());
            }
            self.position += 1;
            start = self.starts[self.position as usize];
        }

        // push the template text first
        let raw = self.slice(self.cursor, start.pos);
        let text = match start.trim {
            Trim::Whitespace => rtrim(raw),
            Trim::Line => rtrim_line(raw),
            Trim::None => raw,
        };
        self.push_token(
            TokenType::Text,
            TokenValue::Str(normalize_newlines(text)),
            None,
            None,
        );
        self.advance_to(start.pos);

        match start.kind {
            StartKind::DocComment => {
                self.advance_by(start.len);
                self.lex_comment(true)
            }
            StartKind::Comment => {
                self.advance_by(start.len);
                self.lex_comment(false)
            }
            StartKind::Block => {
                let (line, cursor) = (self.line, self.cursor);
                self.advance_by(start.len);
                if let Some(len) = self.match_verbatim_open(self.cursor) {
                    self.documentation.clear();
                    self.advance_by(len);
                    self.lex_raw_data()
                } else if let Some((len, line_number)) = self.match_line_directive(self.cursor) {
                    self.documentation.clear();
                    self.advance_by(len);
                    self.line = line_number;
                    Ok(())
                } else {
                    self.push_token(
                        TokenType::BlockStart,
                        TokenValue::Str(String::new()),
                        Some(cursor),
                        Some(line),
                    );
                    self.push_state(State::Block);
                    self.var_block_line = self.line;
                    Ok(())
                }
            }
            StartKind::Variable => {
                let (line, cursor) = (self.line, self.cursor);
                self.advance_by(start.len);
                self.push_token(
                    TokenType::VarStart,
                    TokenValue::Str(String::new()),
                    Some(cursor),
                    Some(line),
                );
                self.push_state(State::Var);
                self.var_block_line = self.line;
                Ok(())
            }
        }
    }
}
