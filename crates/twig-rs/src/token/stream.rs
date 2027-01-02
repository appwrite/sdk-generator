//! The token stream (port of `Twig\TokenStream`).

use super::item::{Token, Values};
use super::kind::TokenType;
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::source::Source;
use std::fmt;

/// A stream of tokens with a cursor and Twig's parser-facing helpers.
#[derive(Debug, Clone)]
pub struct TokenStream {
    tokens: Vec<Token>,
    current: usize,
    source: Source,
    deprecations: Vec<Deprecation>,
}

impl TokenStream {
    /// Creates a stream. An empty token list gets a single EOF token so that
    /// [`TokenStream::current`] is always defined.
    pub fn new(mut tokens: Vec<Token>, source: Source) -> Self {
        if tokens.is_empty() {
            tokens.push(Token::new(TokenType::Eof, "", 1));
        }
        Self {
            tokens,
            current: 0,
            source,
            deprecations: Vec::new(),
        }
    }

    /// Attaches deprecations collected while lexing (builder style).
    pub fn with_deprecations(mut self, deprecations: Vec<Deprecation>) -> Self {
        self.deprecations = deprecations;
        self
    }

    /// Deprecations collected while lexing.
    pub fn deprecations(&self) -> &[Deprecation] {
        &self.deprecations
    }

    /// All tokens, including those already consumed.
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// Position of the pointer in [`TokenStream::tokens`].
    pub fn position(&self) -> usize {
        self.current
    }

    /// `getSourceContext()`
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Inserts tokens at the current position (`injectTokens()`).
    pub fn inject_tokens(&mut self, tokens: Vec<Token>) {
        let at = self.current.min(self.tokens.len());
        self.tokens.splice(at..at, tokens);
    }

    /// Token at `index`, clamped to the last token (PHP would fail on undefined indexes).
    fn at(&self, index: usize) -> &Token {
        let last = self.tokens.len() - 1;
        &self.tokens[index.min(last)]
    }

    fn unexpected_end(&self, index: usize) -> Error {
        Error::syntax("Unexpected end of template.")
            .at_line(self.at(index).line())
            .in_source(&self.source)
    }

    /// The current token (`getCurrent()`).
    pub fn current(&self) -> &Token {
        self.at(self.current)
    }

    /// Advances the pointer and returns the old token, even when it fails at the end like PHP.
    /// Not an `Iterator`; mirrors `TokenStream::next()`.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<Token, Error> {
        self.current += 1;
        if self.current >= self.tokens.len() {
            return Err(self.unexpected_end(self.current - 1));
        }
        Ok(self.tokens[self.current - 1].clone())
    }

    /// Tests the current token, advances and returns it when it matches.
    pub fn next_if(
        &mut self,
        token_type: TokenType,
        values: Values<'_>,
    ) -> Result<Option<Token>, Error> {
        if self.current().test(token_type, values) {
            self.next().map(Some)
        } else {
            Ok(None)
        }
    }

    /// Tests the current token and returns it, or fails with Twig's message.
    pub fn expect(
        &mut self,
        token_type: TokenType,
        values: Values<'_>,
        message: Option<&str>,
    ) -> Result<Token, Error> {
        let token = self.current().clone();
        if !token.test(token_type, values) {
            let prefix = match message {
                Some(m) if !m.is_empty() && m != "0" => format!("{m}. "),
                _ => String::new(),
            };
            let of_value = if token.value().is_truthy() {
                format!(" of value \"{}\"", token.value())
            } else {
                String::new()
            };
            let with_value = if values.is_truthy() {
                match values {
                    Values::One(v) => format!(" with value \"{v}\""),
                    _ => " with value \"Array\"".to_owned(),
                }
            } else {
                String::new()
            };
            return Err(Error::syntax(format!(
                "{prefix}Unexpected token \"{}\"{of_value} (\"{}\" expected{with_value}).",
                token.to_english(),
                token_type.to_english(),
            ))
            .at_line(token.line())
            .in_source(&self.source)
            .at_column(self.source.column_at(token.offset())));
        }
        self.next()?;
        Ok(token)
    }

    /// Looks `number` tokens ahead of the pointer.
    pub fn look(&self, number: usize) -> Result<&Token, Error> {
        let index = self.current + number;
        if index >= self.tokens.len() {
            return Err(self.unexpected_end((index).saturating_sub(1)));
        }
        Ok(&self.tokens[index])
    }

    /// Tests the current token.
    pub fn test(&self, token_type: TokenType, values: Values<'_>) -> bool {
        self.current().test(token_type, values)
    }

    /// Checks if the end of the stream was reached.
    pub fn is_eof(&self) -> bool {
        self.current().test_type(TokenType::Eof)
    }
}

impl fmt::Display for TokenStream {
    /// One token per line (`__toString()`).
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, token) in self.tokens.iter().enumerate() {
            if i > 0 {
                f.write_str("\n")?;
            }
            write!(f, "{token}")?;
        }
        Ok(())
    }
}
