//! Expressions inside `{% %}`, `{{ }}` and `#{ }` (`Lexer::lexExpression()`).

use super::numbers::number_value;
use super::states::{Bracket, Run, State};
use crate::error::Error;
use crate::token::{TokenType, TokenValue};

/// `Lexer::PUNCTUATION`
const PUNCTUATION: &[u8] = b"()[]{}?:.,|";

/// `REGEX_NAME` first character: `[a-zA-Z_\x7f-\xff]`.
fn is_name_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f
}

fn is_name_char(b: u8) -> bool {
    is_name_start(b) || b.is_ascii_digit()
}

impl Run<'_> {
    pub(super) fn lex_block(&mut self) -> Result<(), Error> {
        if self.brackets.is_empty()
            && let Some(len) = self.match_block_end(self.cursor)
        {
            self.push_closing_token(TokenType::BlockEnd, self.cursor, len);
            self.pop_state();
            return Ok(());
        }
        self.lex_expression()
    }

    pub(super) fn lex_var(&mut self) -> Result<(), Error> {
        if self.brackets.is_empty()
            && let Some(len) = self.match_var_end(self.cursor)
        {
            self.push_closing_token(TokenType::VarEnd, self.cursor, len);
            self.pop_state();
            return Ok(());
        }
        self.lex_expression()
    }

    pub(super) fn lex_expression(&mut self) -> Result<(), Error> {
        let spaces = self.count_space(self.cursor);
        if spaces > 0 {
            self.advance_by(spaces);
            if self.cursor >= self.end {
                let what = if self.state == State::Block {
                    "block"
                } else {
                    "variable"
                };
                return Err(self.syntax_error(
                    format!("Unclosed \"{what}\"."),
                    self.var_block_line,
                    None,
                ));
            }
        }
        let Some(&byte) = self.bytes.get(self.cursor) else {
            return Ok(());
        };

        let lexer = self.lexer;
        if let Some((end, operator)) = lexer.operators.match_at(self.bytes, self.cursor) {
            if matches!(operator.as_str(), "{" | "(" | "[") {
                self.check_brackets(&operator)?;
            }
            self.push_token(TokenType::Operator, TokenValue::Str(operator), None, None);
            self.advance_to(end);
        } else if is_name_start(byte) {
            let len = self.bytes[self.cursor..]
                .iter()
                .take_while(|&&b| is_name_char(b))
                .count();
            let name = self.slice(self.cursor, self.cursor + len).to_owned();
            self.push_token(TokenType::Name, TokenValue::Str(name), None, None);
            self.advance_by(len);
        } else if let Some(end) = self.match_number() {
            let value = number_value(self.slice(self.cursor, end));
            self.push_token(TokenType::Number, value, None, None);
            self.advance_to(end);
        } else if PUNCTUATION.contains(&byte) {
            let text = char::from(byte).to_string();
            self.check_brackets(&text)?;
            self.push_token(TokenType::Punctuation, TokenValue::Str(text), None, None);
            self.advance_by(1);
        } else if let Some(end) = self.match_simple_string() {
            self.lex_simple_string(end);
        } else if byte == b'"' {
            self.brackets.push((Bracket::Quote, self.line));
            self.push_state(State::String);
            self.advance_by(1);
        } else if let Some(len) = self.match_inline_comment() {
            self.lex_inline_comment(len);
        } else {
            return Err(self.unexpected_character());
        }
        Ok(())
    }

    /// `checkBrackets()`: tracks `{ ( [` and verifies the closing counterparts.
    pub(super) fn check_brackets(&mut self, code: &str) -> Result<(), Error> {
        let opening = match code {
            "{" => Some(Bracket::Brace),
            "(" => Some(Bracket::Paren),
            "[" => Some(Bracket::Square),
            _ => None,
        };
        if let Some(bracket) = opening {
            self.brackets.push((bracket, self.line));
            return Ok(());
        }
        if !matches!(code, "}" | ")" | "]") {
            return Ok(());
        }
        let Some((expect, line)) = self.brackets.pop() else {
            return Err(self.syntax_error(
                format!("Unexpected \"{code}\"."),
                self.line,
                Some(self.source.column(self.cursor)),
            ));
        };
        let matches = matches!(
            (expect, code),
            (Bracket::Brace, "}") | (Bracket::Paren, ")") | (Bracket::Square, "]")
        );
        if !matches {
            let text = self.bracket_text(expect);
            return Err(self.syntax_error(format!("Unclosed \"{text}\"."), line, None));
        }
        Ok(())
    }

    pub(super) fn bracket_text(&self, bracket: Bracket) -> &str {
        match bracket {
            Bracket::Brace => "{",
            Bracket::Paren => "(",
            Bracket::Square => "[",
            Bracket::Quote => "\"",
            Bracket::Interpolation => &self.lexer.options.interpolation.0,
        }
    }
}
