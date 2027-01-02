//! The `html_attr` and `html_attr_relaxed` strategies (adapted from Zend Framework's
//! `Escaper`, as in `EscaperRuntime`).

use std::fmt::Write;

fn keep(ch: char, relaxed: bool) -> bool {
    ch.is_ascii_alphanumeric()
        || matches!(ch, ',' | '.' | '-' | '_')
        || (relaxed && matches!(ch, ':' | '@' | '[' | ']'))
}

/// Escapes with hex entities; control characters undefined in HTML become `&#xFFFD;`.
pub fn escape_html_attr(s: &str, relaxed: bool) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for ch in s.chars() {
        if keep(ch, relaxed) {
            out.push(ch);
            continue;
        }
        let cp = u32::from(ch);
        // PHP tests the first byte: for a multi-byte character it is never in these ranges.
        if cp < 0x80 {
            if (cp <= 0x1F && !matches!(ch, '\t' | '\n' | '\r')) || cp == 0x7F {
                out.push_str("&#xFFFD;");
                continue;
            }
            match ch {
                '"' => out.push_str("&quot;"),
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                _ => {
                    let _ = write!(out, "&#x{cp:02X};");
                }
            }
        } else {
            let _ = write!(out, "&#x{cp:04X};");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_and_relaxed_safe_sets() {
        assert_eq!(escape_html_attr("a,.-_Z9", false), "a,.-_Z9");
        assert_eq!(escape_html_attr(":@[]", false), "&#x3A;&#x40;&#x5B;&#x5D;");
        assert_eq!(escape_html_attr(":@[]", true), ":@[]");
    }

    #[test]
    fn named_and_numeric_entities() {
        assert_eq!(
            escape_html_attr("\"&<>'", false),
            "&quot;&amp;&lt;&gt;&#x27;"
        );
        assert_eq!(
            escape_html_attr(" \t\n\r", false),
            "&#x20;&#x09;&#x0A;&#x0D;"
        );
    }

    #[test]
    fn undefined_controls_become_the_replacement_character() {
        assert_eq!(
            escape_html_attr("\u{0}\u{1f}\u{7f}", false),
            "&#xFFFD;&#xFFFD;&#xFFFD;"
        );
        // C1 controls are two bytes in UTF-8, so PHP escapes them numerically.
        assert_eq!(escape_html_attr("\u{80}\u{9f}", false), "&#x0080;&#x009F;");
        assert_eq!(
            escape_html_attr("é€\u{1F600}", false),
            "&#x00E9;&#x20AC;&#x1F600;"
        );
    }
}
