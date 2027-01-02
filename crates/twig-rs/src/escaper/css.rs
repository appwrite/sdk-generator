//! The `css` strategy of `EscaperRuntime::escape()`.

use std::fmt::Write;

/// Escapes every character outside `[a-zA-Z0-9]` as `\HEX ` (code point, upper-case hex).
pub fn escape_css(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else {
            let _ = write!(out, "\\{:X} ", u32::from(ch));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_non_alphanumerics_as_hex() {
        assert_eq!(escape_css("abc123"), "abc123");
        assert_eq!(escape_css("a b"), "a\\20 b");
        assert_eq!(escape_css("\u{0}<>\"'"), "\\0 \\3C \\3E \\22 \\27 ");
        assert_eq!(escape_css("é\u{1F600}"), "\\E9 \\1F600 ");
    }
}
