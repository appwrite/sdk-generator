//! Compile-time validation of the regular expression of `matches`.
//!
//! Only the PCRE delimiter and modifier checks are reproduced; errors in the
//! pattern body surface when the engine compiles it.

use super::node::{Attr, Node};
use crate::error::Error;

/// Validates the pattern of a constant `matches` operand.
pub fn check_regex(constant: &Node, line: usize) -> Result<(), Error> {
    let pattern = match constant.attr("value") {
        Some(Attr::Str(s)) => s.clone(),
        Some(Attr::Int(i)) => i.to_string(),
        Some(Attr::Float(f)) => crate::token::TokenValue::Float(*f).to_string(),
        Some(Attr::Bool(true)) => "1".to_owned(),
        _ => String::new(),
    };
    match delimiter_error(&pattern) {
        Some(reason) => Err(Error::syntax(format!(
            "Regexp \"{pattern}\" passed to \"matches\" is not valid: {reason}."
        ))
        .at_line(line)),
        None => Ok(()),
    }
}

fn delimiter_error(pattern: &str) -> Option<String> {
    let trimmed = pattern.trim_start_matches([' ', '\t', '\n', '\r', '\x0b', '\x0c']);
    let mut chars = trimmed.chars();
    let Some(delimiter) = chars.next() else {
        return Some("Empty regular expression".to_owned());
    };
    if delimiter.is_ascii_alphanumeric() || delimiter == '\\' || delimiter == '\0' {
        return Some("Delimiter must not be alphanumeric, backslash, or NUL byte".to_owned());
    }
    let end = match delimiter {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        other => other,
    };
    let body: Vec<char> = chars.collect();
    let mut i = 0;
    let mut depth = 1usize;
    let mut found = None;
    while i < body.len() {
        let c = body[i];
        if c == '\\' {
            i += 2;
            continue;
        }
        if end != delimiter {
            if c == delimiter {
                depth += 1;
            } else if c == end {
                depth -= 1;
                if depth == 0 {
                    found = Some(i);
                    break;
                }
            }
        } else if c == end {
            found = Some(i);
            break;
        }
        i += 1;
    }
    let Some(close) = found else {
        return Some(if end == delimiter {
            format!("No ending delimiter '{delimiter}' found")
        } else {
            format!("No ending matching delimiter '{end}' found")
        });
    };
    for modifier in &body[close + 1..] {
        match modifier {
            'i' | 'm' | 's' | 'x' | 'A' | 'D' | 'S' | 'U' | 'X' | 'u' | 'J' | 'n' | ' ' | '\n'
            | '\r' => {}
            other => return Some(format!("Unknown modifier '{other}'")),
        }
    }
    None
}
