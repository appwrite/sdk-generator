//! `preg_match()` for the `matches` operator.
//!
//! Parses delimiters, modifiers and leading `(*VERB)` settings, then runs the dependency-free
//! [`compact`] matcher. Unsupported constructs (recursion, conditionals, most verbs) are
//! `NotImplemented`, never approximated.

mod compact;
mod verbs;

use crate::error::Error;

/// PHP's default `pcre.backtrack_limit`.
pub(super) const DEFAULT_BACKTRACK_LIMIT: usize = 1_000_000;

/// A parsed `matches` request: pattern pieces after delimiter, modifier and leading-verb handling.
pub(super) struct Request<'a> {
    pub pattern: &'a str,
    pub body: &'a str,
    pub flags: &'a str,
    pub match_limit: Option<usize>,
    pub subject: &'a str,
}

pub(crate) fn has_utf8_flag(pattern: &str) -> bool {
    let Some(open) = pattern.chars().next() else {
        return false;
    };
    let close = closing_delimiter(open);
    pattern
        .rfind(close)
        .filter(|e| *e > 0)
        .is_some_and(|e| pattern[e + close.len_utf8()..].contains('u'))
}

fn closing_delimiter(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        c => c,
    }
}

/// `preg_match($pattern, $subject)` as a boolean.
///
/// A host-supplied ceiling bounds backtracking; a leading `(*LIMIT_MATCH=n)` may lower it.
/// Engines count steps differently from PCRE, so only the existence of a limit error is faithful.
pub(crate) fn matches(pattern: &str, subject: &str, backtrack_limit: usize) -> Result<bool, Error> {
    let mut chars = pattern.chars();
    let Some(open) = chars
        .next()
        .filter(|c| !c.is_alphanumeric() && *c != '\\' && !c.is_whitespace())
    else {
        return Err(invalid(
            pattern,
            ": Delimiter must not be alphanumeric, backslash, or NUL",
        ));
    };
    let close = closing_delimiter(open);
    let Some(end) = pattern.rfind(close).filter(|e| *e > 0) else {
        return Err(invalid(
            pattern,
            format!(": No ending delimiter '{close}' found"),
        ));
    };
    let body = &pattern[open.len_utf8()..end];
    let flags = &pattern[end + close.len_utf8()..];
    let mut prefix = String::new();
    for f in flags.chars() {
        match f {
            'i' | 'm' | 's' | 'x' => prefix.push(f),
            'u' | 'D' | 'U' | 'S' | 'A' => {}
            other => return Err(invalid(pattern, format!(": Unknown modifier '{other}'"))),
        }
    }
    let (options, body) = verbs::leading_verbs(body)?;
    let request = Request {
        pattern,
        body,
        flags: &prefix,
        match_limit: Some(
            options
                .match_limit
                .unwrap_or(backtrack_limit)
                .min(backtrack_limit),
        ),
        subject,
    };
    compact::run(&request)
}

fn invalid(pattern: &str, detail: impl std::fmt::Display) -> Error {
    Error::runtime(format!(
        "Regexp \"{pattern}\" passed to \"matches\" is not valid{detail}"
    ))
}

fn limit_error(pattern: &str) -> Error {
    Error::runtime(format!(
        "Regexp \"{pattern}\" passed to \"matches\" failed: Backtrack limit exhausted."
    ))
}

#[cfg(test)]
mod tests;
