//! Lexer run state: cursor, line counter, state stack, bracket stack, tokens.

use super::Lexer;
use super::starts::Start;
use super::whitespace::is_trim_default;
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::source::Source;
use crate::token::{Token, TokenType, TokenValue};

/// The five lexer states of `Twig\Lexer` (`STATE_DATA` ... `STATE_INTERPOLATION`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    Data,
    Block,
    Var,
    String,
    Interpolation,
}

/// An open bracket waiting for its closing counterpart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bracket {
    Brace,
    Paren,
    Square,
    /// An opening double quote.
    Quote,
    /// The interpolation opener (`#{`).
    Interpolation,
}

/// Mutable state of one `tokenize()` call.
pub(super) struct Run<'a> {
    pub lexer: &'a Lexer,
    pub source: &'a Source,
    pub code: &'a str,
    pub bytes: &'a [u8],
    pub cursor: usize,
    pub end: usize,
    pub line: usize,
    pub state: State,
    pub states: Vec<State>,
    pub brackets: Vec<(Bracket, usize)>,
    pub tokens: Vec<Token>,
    pub starts: Vec<Start>,
    /// Index into `starts` of the last consumed tag start (`-1` before the first).
    pub position: isize,
    pub var_block_line: usize,
    pub documentation: Vec<String>,
    pub deprecations: Vec<Deprecation>,
}

impl<'a> Run<'a> {
    pub fn new(lexer: &'a Lexer, source: &'a Source) -> Self {
        let code = source.code();
        Self {
            lexer,
            source,
            code,
            bytes: code.as_bytes(),
            cursor: 0,
            end: code.len(),
            line: 1,
            state: State::Data,
            states: Vec::new(),
            brackets: Vec::new(),
            tokens: Vec::new(),
            starts: Vec::new(),
            position: -1,
            var_block_line: 1,
            documentation: Vec::new(),
            deprecations: Vec::new(),
        }
    }

    /// `substr($code, $from, $to - $from)`; empty when out of range.
    pub fn slice(&self, from: usize, to: usize) -> &'a str {
        self.code.get(from..to).unwrap_or("")
    }

    pub fn syntax_error(&self, message: String, line: usize, column: Option<usize>) -> Error {
        Error::syntax(message)
            .at_line(line)
            .in_source(self.source)
            .at_column(column)
    }

    pub fn unexpected_character(&self) -> Error {
        let ch = self
            .code
            .get(self.cursor..)
            .and_then(|s| s.chars().next())
            .unwrap_or('\0');
        self.syntax_error(
            format!("Unexpected character \"{ch}\"."),
            self.line,
            Some(self.source.column(self.cursor)),
        )
    }

    pub fn push_state(&mut self, state: State) {
        self.states.push(self.state);
        self.state = state;
    }

    pub fn pop_state(&mut self) {
        self.state = self.states.pop().unwrap_or(State::Data);
    }

    /// `moveCursor()` to an absolute offset: counts `\n`, `\r\n` and `\r` once each.
    pub fn advance_to(&mut self, new_cursor: usize) {
        let new_cursor = new_cursor.min(self.end);
        let chunk = self.bytes.get(self.cursor..new_cursor).unwrap_or(&[]);
        self.line += count_newlines(chunk);
        self.cursor = new_cursor;
    }

    pub fn advance_by(&mut self, len: usize) {
        self.advance_to(self.cursor + len);
    }

    /// `pushToken()`: skips empty text and attaches pending documentation.
    pub fn push_token(
        &mut self,
        token_type: TokenType,
        value: TokenValue,
        offset: Option<usize>,
        line: Option<usize>,
    ) {
        if token_type == TokenType::Text && matches!(&value, TokenValue::Str(s) if s.is_empty()) {
            return;
        }
        let documentation = if !self.documentation.is_empty()
            && (token_type != TokenType::Text || !is_blank(value.as_str().unwrap_or("")))
        {
            Some(std::mem::take(&mut self.documentation).join("\n"))
        } else {
            None
        };
        let offset = offset.unwrap_or(self.cursor);
        self.tokens.push(
            Token::new(token_type, value, line.unwrap_or(self.line))
                .with_offset(offset)
                .with_column(Some(self.source.column(offset)))
                .with_documentation(documentation),
        );
    }

    pub fn push_empty(&mut self, token_type: TokenType) {
        self.push_token(token_type, TokenValue::Str(String::new()), None, None);
    }

    /// `pushClosingToken()`: consumes the closing delimiter (`len` bytes at `at`).
    pub fn push_closing_token(&mut self, token_type: TokenType, at: usize, len: usize) {
        let matched = self.bytes.get(at..at + len).unwrap_or(&[]);
        let leading = matched.iter().take_while(|&&b| is_trim_default(b)).count();
        self.advance_by(leading);
        self.push_empty(token_type);
        self.advance_to(at + len);
    }

    pub fn add_documentation(&mut self, text: &str) {
        let normalized = normalize_newlines(text);
        let trimmed = trim_default(&normalized);
        if !trimmed.is_empty() {
            self.documentation.push(trimmed.to_owned());
        }
    }

    pub fn deprecate(&mut self, version: &str, message: String) {
        self.deprecations.push(Deprecation::twig(version, message));
    }
}

/// `str_replace(["\r\n", "\r"], "\n", $text)`
pub(super) fn normalize_newlines(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_owned();
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Number of newlines in `chunk`, counting `\r\n` and lone `\r` as one.
fn count_newlines(chunk: &[u8]) -> usize {
    let mut count = 0;
    let mut i = 0;
    while i < chunk.len() {
        match chunk[i] {
            b'\n' => count += 1,
            b'\r' => {
                count += 1;
                if chunk.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    count
}

/// PHP `trim()` with default characters.
pub(super) fn trim_default(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_ascii() && is_trim_default(c as u8))
}

fn is_blank(text: &str) -> bool {
    trim_default(text).is_empty()
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn newline_counting_treats_crlf_as_one() {
        assert_eq!(count_newlines(b"a\r\nb\rc\nd"), 3);
        assert_eq!(count_newlines(b"\r"), 1);
        assert_eq!(count_newlines(b"\n\r\n"), 2);
        assert_eq!(count_newlines(b"abc"), 0);
    }

    #[test]
    fn helpers() {
        assert_eq!(normalize_newlines("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(normalize_newlines("abc"), "abc");
        assert_eq!(trim_default(" \t\0x\n"), "x");
        assert!(is_blank(" \n"));
    }
}
