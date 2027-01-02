//! The [`Token`] type (port of `Twig\Token`).

use super::kind::TokenType;
use super::value::TokenValue;
use std::fmt;

/// Expected token values for [`Token::test`]: `null`, a string, or an array of strings (PHP `$values`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Values<'a> {
    /// Any value (PHP `null`).
    #[default]
    Any,
    /// A single value (compared loosely, like PHP's `==`).
    One(&'a str),
    /// Any of the values (compared strictly, like `in_array(..., true)`).
    OneOf(&'a [&'a str]),
}

impl Values<'_> {
    /// PHP truthiness of the `$values` argument.
    pub(crate) fn is_truthy(&self) -> bool {
        match self {
            Values::Any => false,
            Values::One(s) => !s.is_empty() && *s != "0",
            Values::OneOf(list) => !list.is_empty(),
        }
    }
}

impl<'a> From<&'a str> for Values<'a> {
    fn from(s: &'a str) -> Self {
        Values::One(s)
    }
}

impl<'a> From<&'a [&'a str]> for Values<'a> {
    fn from(s: &'a [&'a str]) -> Self {
        Values::OneOf(s)
    }
}

/// Tokens that Twig 3.21+ lexes as operators but that used to be punctuation.
const LEGACY_PUNCTUATION_OPERATORS: [&str; 6] = ["(", "[", "|", ".", "?", "?:"];

/// A lexed token with its source position.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    token_type: TokenType,
    value: TokenValue,
    line: usize,
    offset: Option<usize>,
    column: Option<usize>,
    documentation: Option<String>,
}

impl Token {
    /// A token of `token_type` at `line`.
    pub fn new(token_type: TokenType, value: impl Into<TokenValue>, line: usize) -> Self {
        Self {
            token_type,
            value: value.into(),
            line,
            offset: None,
            column: None,
            documentation: None,
        }
    }

    /// Sets the byte offset in the original source (builder style).
    pub fn with_offset(mut self, offset: usize) -> Self {
        self.offset = Some(offset);
        self
    }

    /// Sets the 1-based column (builder style).
    pub fn with_column(mut self, column: Option<usize>) -> Self {
        self.column = column;
        self
    }

    /// Attaches a preceding doc comment.
    pub fn with_documentation(mut self, documentation: Option<String>) -> Self {
        self.documentation = documentation;
        self
    }

    /// The token type.
    pub fn token_type(&self) -> TokenType {
        self.token_type
    }

    /// The token value.
    pub fn value(&self) -> &TokenValue {
        &self.value
    }

    /// The string value, or `""` for numbers.
    pub fn str_value(&self) -> &str {
        self.value.as_str().unwrap_or("")
    }

    /// The template line.
    pub fn line(&self) -> usize {
        self.line
    }

    /// Byte offset of the lexeme in the original (un-normalised) source.
    pub fn offset(&self) -> Option<usize> {
        self.offset
    }

    /// 1-based column (in bytes) of the lexeme.
    pub fn column(&self) -> Option<usize> {
        self.column
    }

    /// The doc comment attached to the token.
    pub fn documentation(&self) -> Option<&str> {
        self.documentation.as_deref()
    }

    /// `Token::toEnglish()`.
    pub fn to_english(&self) -> &'static str {
        self.token_type.to_english()
    }

    /// Port of `Token::test($type, $values)`.
    pub fn test(&self, token_type: TokenType, values: Values<'_>) -> bool {
        match token_type {
            TokenType::Arrow => {
                return self.token_type == TokenType::Operator && self.str_value() == "=>";
            }
            TokenType::Spread => {
                return self.token_type == TokenType::Operator && self.str_value() == "...";
            }
            _ => {}
        }
        let mut type_matches = self.token_type == token_type;
        if !type_matches
            && token_type == TokenType::Operator
            && self.token_type == TokenType::Punctuation
        {
            type_matches = if values.is_truthy() {
                match values {
                    Values::One(v) => LEGACY_PUNCTUATION_OPERATORS.contains(&v),
                    Values::OneOf(list) => list
                        .iter()
                        .any(|v| LEGACY_PUNCTUATION_OPERATORS.contains(v)),
                    Values::Any => false,
                }
            } else {
                true
            };
        }
        type_matches
            && match values {
                Values::Any => true,
                Values::OneOf(list) => {
                    matches!(&self.value, TokenValue::Str(s) if list.contains(&s.as_str()))
                }
                Values::One(v) => self.value.loose_eq(v),
            }
    }

    /// Shorthand for `test(type, Values::Any)`.
    pub fn test_type(&self, token_type: TokenType) -> bool {
        self.test(token_type, Values::Any)
    }

    /// Shorthand for PHP's `test('name')`: a `NAME_TYPE` token with that value.
    pub fn test_name(&self, name: &str) -> bool {
        self.test(TokenType::Name, Values::One(name))
    }
}

impl fmt::Display for Token {
    /// Port of `Token::__toString()`: `NAME_TYPE(foo)`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.token_type.short_name(), self.value)
    }
}
