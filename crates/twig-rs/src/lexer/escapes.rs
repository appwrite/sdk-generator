//! String escape processing (`Lexer::stripcslashes()`).

use super::states::Run;

fn special_char(c: u8) -> Option<u8> {
    match c {
        b'f' => Some(0x0c),
        b'n' => Some(b'\n'),
        b'r' => Some(b'\r'),
        b't' => Some(b'\t'),
        b'v' => Some(0x0b),
        _ => None,
    }
}

impl Run<'_> {
    /// Port of `Twig\Lexer::stripcslashes()`; unknown escapes drop the backslash and
    /// record a Twig 4 deprecation. Invalid UTF-8 from `\x`/octal escapes is converted lossily.
    pub(super) fn stripcslashes(&mut self, input: &str, quote: u8) -> String {
        let s = input.as_bytes();
        let len = s.len();
        let mut out: Vec<u8> = Vec::with_capacity(len);
        let mut i = 0;
        while i < len {
            let Some(rel) = s[i..].iter().position(|&b| b == b'\\') else {
                out.extend_from_slice(&s[i..]);
                break;
            };
            out.extend_from_slice(&s[i..i + rel]);
            i += rel + 1;
            if i >= len {
                out.push(b'\\');
                break;
            }
            let next = s[i];
            if let Some(special) = special_char(next) {
                out.push(special);
            } else if next == b'\\' {
                out.push(b'\\');
            } else if next == b'\'' || next == b'"' {
                if next != quote {
                    self.deprecate_escape(input, i);
                }
                out.push(next);
            } else if next == b'#' && s.get(i + 1) == Some(&b'{') {
                out.extend_from_slice(b"#{");
                i += 1;
            } else if next == b'x' && s.get(i + 1).is_some_and(u8::is_ascii_hexdigit) {
                i += 1;
                let mut value = hex_value(s[i]);
                if let Some(&d) = s.get(i + 1).filter(|d| d.is_ascii_hexdigit()) {
                    i += 1;
                    value = value * 16 + hex_value(d);
                }
                out.push(value);
            } else if (b'0'..=b'7').contains(&next) {
                let mut value = u32::from(next - b'0');
                let mut digits = 1;
                while digits < 3
                    && let Some(&d) = s.get(i + 1).filter(|d| (b'0'..=b'7').contains(d))
                {
                    i += 1;
                    digits += 1;
                    value = value * 8 + u32::from(d - b'0');
                }
                out.push((value % 256) as u8);
            } else {
                self.deprecate_escape(input, i);
                out.push(next);
            }
            i += 1;
        }
        match String::from_utf8(out) {
            Ok(s) => s,
            Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
        }
    }

    fn deprecate_escape(&mut self, input: &str, index: usize) {
        let ch = input
            .get(index..)
            .and_then(|r| r.chars().next())
            .unwrap_or('\\');
        let message = format!(
            "Character \"{ch}\" should not be escaped; the \"\\\" character is ignored in Twig 3 but will not be in Twig 4. Please remove the extra \"\\\" character at position {} in \"{}\" at line {}.",
            index + 1,
            self.source.name(),
            self.line
        );
        self.deprecate("3.12", message);
    }
}

fn hex_value(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'a'..=b'f' => b - b'a' + 10,
        _ => b - b'A' + 10,
    }
}
