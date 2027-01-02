//! The `js` strategy of `EscaperRuntime::escape()`.

use std::fmt::Write;

/// Escapes every character outside `[a-zA-Z0-9,._]` as `\uHHHH` (surrogate pairs
/// outside the BMP), with the short sequences JSON and JavaScript share.
pub fn escape_js(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, ',' | '.' | '_') {
            out.push(ch);
            continue;
        }
        match ch {
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => {
                let cp = u32::from(c);
                if cp < 0x10000 {
                    let _ = write!(out, "\\u{cp:04X}");
                } else {
                    let u = cp - 0x10000;
                    let _ = write!(
                        out,
                        "\\u{:04X}\\u{:04X}",
                        0xD800 | (u >> 10),
                        0xDC00 | (u & 0x3FF)
                    );
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_safe_set() {
        assert_eq!(escape_js("abcXYZ019,._"), "abcXYZ019,._");
    }

    #[test]
    fn short_and_unicode_escapes() {
        assert_eq!(escape_js("\\/\u{8}\u{c}\n\r\t"), "\\\\\\/\\b\\f\\n\\r\\t");
        assert_eq!(
            escape_js("<'\" &>"),
            "\\u003C\\u0027\\u0022\\u0020\\u0026\\u003E"
        );
        assert_eq!(escape_js("\u{0}\u{1f}"), "\\u0000\\u001F");
        assert_eq!(escape_js("é€"), "\\u00E9\\u20AC");
    }

    #[test]
    fn splits_astral_characters_into_surrogates() {
        assert_eq!(escape_js("\u{1F600}"), "\\uD83D\\uDE00");
        assert_eq!(escape_js("\u{10000}"), "\\uD800\\uDC00");
        assert_eq!(escape_js("\u{10FFFF}"), "\\uDBFF\\uDFFF");
    }
}
