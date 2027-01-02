//! The operator table of the lexer (`Lexer::getOperatorRegex()`).
//!
//! PHP compiles all operator tokens into one alternation, longest first; here the
//! tokens are kept in that order and matched by hand.

use super::whitespace::is_space;

/// Operator tokens of `CoreExtension::getExpressionParsers()` in registration order.
pub const DEFAULT_OPERATOR_TOKENS: &[&str] = &[
    "not",
    "...",
    "-",
    "+",
    "(",
    "?:",
    "? :",
    "??",
    "or",
    "xor",
    "and",
    "b-or",
    "b-xor",
    "b-and",
    "==",
    "!=",
    "<=>",
    "<",
    ">",
    ">=",
    "<=",
    "not in",
    "in",
    "matches",
    "starts with",
    "ends with",
    "has some",
    "has every",
    "===",
    "!==",
    "..",
    "+",
    "-",
    "~",
    "*",
    "/",
    "//",
    "%",
    "**",
    "?",
    "=",
    "is",
    "is not",
    "|",
    "(",
    ".",
    "?.",
    "[",
    "=>",
];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Operator {
    /// Words separated by one-or-more whitespace characters in the source text.
    words: Vec<String>,
    /// The operator as registered (its length decides the match order).
    token: String,
    /// Begins with a letter: must not follow `.` or `|`.
    check_before: bool,
    /// Ends with a letter: must be followed by whitespace, `(`, `)`, `[` or `{`.
    check_after: bool,
}

/// An ordered set of operator tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorSet {
    operators: Vec<Operator>,
    /// Indices into `operators` per first byte, preserving match order.
    by_first_byte: Vec<Vec<usize>>,
}

impl Default for OperatorSet {
    fn default() -> Self {
        Self::new(DEFAULT_OPERATOR_TOKENS.iter().copied())
    }
}

impl OperatorSet {
    /// Builds a set from tokens in registration order, sorted longest first (stable,
    /// like PHP's `arsort`). A token with a space (`not in`) matches any whitespace.
    pub fn new<I, S>(tokens: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut operators: Vec<Operator> = Vec::new();
        for token in tokens {
            let token = token.as_ref();
            let words: Vec<String> = token.split_whitespace().map(str::to_owned).collect();
            if words.is_empty() || operators.iter().any(|o| o.token == token) {
                continue;
            }
            let bytes = token.as_bytes();
            operators.push(Operator {
                words,
                token: token.to_owned(),
                check_before: bytes.first().is_some_and(u8::is_ascii_alphabetic),
                check_after: bytes.last().is_some_and(u8::is_ascii_alphabetic),
            });
        }
        operators.sort_by_key(|o| std::cmp::Reverse(o.token.len()));
        let mut by_first_byte = vec![Vec::new(); 256];
        for (i, op) in operators.iter().enumerate() {
            if let Some(&b) = op.words.first().and_then(|w| w.as_bytes().first()) {
                by_first_byte[b as usize].push(i);
            }
        }
        Self {
            operators,
            by_first_byte,
        }
    }

    /// The registered tokens in match order.
    pub fn tokens(&self) -> impl Iterator<Item = &str> {
        self.operators.iter().map(|o| o.token.as_str())
    }

    /// Matches an operator at `pos`. Returns the end offset of the matched text
    /// and the operator with whitespace normalised to single spaces.
    pub(super) fn match_at(&self, bytes: &[u8], pos: usize) -> Option<(usize, String)> {
        let first = *bytes.get(pos)?;
        for &i in self.by_first_byte.get(first as usize)? {
            let op = self.operators.get(i)?;
            if let Some(end) = op.match_at(bytes, pos) {
                return Some((end, op.words.join(" ")));
            }
        }
        None
    }
}

impl Operator {
    fn match_at(&self, bytes: &[u8], pos: usize) -> Option<usize> {
        if self.check_before && preceded_by_dot_or_pipe(bytes, pos) {
            return None;
        }
        let mut p = pos;
        for (i, word) in self.words.iter().enumerate() {
            if i > 0 {
                let start = p;
                while bytes.get(p).copied().is_some_and(is_space) {
                    p += 1;
                }
                if p == start {
                    return None;
                }
            }
            if !bytes.get(p..)?.starts_with(word.as_bytes()) {
                return None;
            }
            p += word.len();
        }
        if self.check_after {
            let next = *bytes.get(p)?;
            if !(is_space(next) || matches!(next, b'(' | b')' | b'[' | b'{')) {
                return None;
            }
        }
        Some(p)
    }
}

/// The negative lookbehind `(?<![\.\|]\s|.[\.\|])`.
fn preceded_by_dot_or_pipe(bytes: &[u8], pos: usize) -> bool {
    if pos < 2 {
        return false;
    }
    let (before, prev) = (bytes[pos - 2], bytes[pos - 1]);
    let dot_or_pipe = |b: u8| b == b'.' || b == b'|';
    (dot_or_pipe(before) && is_space(prev)) || (dot_or_pipe(prev) && before != b'\n')
}
