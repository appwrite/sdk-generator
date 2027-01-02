//! Whitespace helpers and the closing-delimiter matchers (`lex_var`,
//! `lex_block`, `lex_comment`, ... in `Lexer::initialize()`).

use super::states::Run;

/// PCRE `\s`: space, `\t`, `\n`, `\v`, `\f`, `\r`.
pub(super) fn is_space(b: u8) -> bool {
    b == b' ' || (0x09..=0x0d).contains(&b)
}

/// PHP `trim()`/`rtrim()` default characters: space, `\t`, `\n`, `\r`, `\0`, `\v`.
pub(super) fn is_trim_default(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b)
}

/// `rtrim($text)`
pub(super) fn rtrim(text: &str) -> &str {
    text.trim_end_matches(|c: char| c.is_ascii() && is_trim_default(c as u8))
}

/// `rtrim($text, " \t\0\x0B")`: like [`rtrim`] but keeps `\r` and `\n`.
pub(super) fn rtrim_line(text: &str) -> &str {
    text.trim_end_matches([' ', '\t', '\0', '\x0b'])
}

/// What a plain closing delimiter may swallow after it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Plain {
    /// Nothing (`}}`, verbatim's `%}`).
    Nothing,
    /// One optional line break (`%}`, `#}`).
    Newline,
}

impl Run<'_> {
    /// Number of consecutive `\s` bytes at `pos`.
    pub(super) fn count_space(&self, pos: usize) -> usize {
        self.bytes
            .get(pos..)
            .map_or(0, |rest| rest.iter().take_while(|&&b| is_space(b)).count())
    }

    /// Matches a closing delimiter at `pos` (regex alternative order: trim, line-trim,
    /// plain); with `with_hash` the `##}` documentation forms are tried first.
    pub(super) fn match_tag_end(
        &self,
        pos: usize,
        end: &str,
        with_hash: bool,
        plain: Plain,
    ) -> Option<usize> {
        let opts = &self.lexer.options;
        let rest = self.bytes.get(pos..)?;
        let hashes: &[&str] = if with_hash { &["#", ""] } else { &[""] };
        for hash in hashes {
            for (marker, line_trim) in [
                (&opts.whitespace_trim, false),
                (&opts.whitespace_line_trim, true),
            ] {
                if marker.is_empty() {
                    continue;
                }
                let delimiter = [marker.as_str(), hash, end].concat();
                if rest.starts_with(delimiter.as_bytes()) {
                    let after = pos + delimiter.len();
                    let trailing = if line_trim {
                        self.bytes.get(after..).map_or(0, |r| {
                            r.iter()
                                .take_while(|b| opts.whitespace_line_chars.as_bytes().contains(b))
                                .count()
                        })
                    } else {
                        self.count_space(after)
                    };
                    return Some(delimiter.len() + trailing);
                }
            }
        }
        if !end.is_empty() && rest.starts_with(end.as_bytes()) {
            let mut len = end.len();
            if plain == Plain::Newline {
                len += match self.bytes.get(pos + len..) {
                    Some([b'\r', b'\n', ..]) => 2,
                    Some([b'\r' | b'\n', ..]) => 1,
                    _ => 0,
                };
            }
            return Some(len);
        }
        None
    }

    /// `lex_var`: `\s*` followed by a variable closing delimiter.
    pub(super) fn match_var_end(&self, pos: usize) -> Option<usize> {
        let ws = self.count_space(pos);
        let end = &self.lexer.options.tag_variable.1;
        self.match_tag_end(pos + ws, end, false, Plain::Nothing)
            .map(|n| ws + n)
    }

    /// `lex_block`: `\s*` followed by a block closing delimiter.
    pub(super) fn match_block_end(&self, pos: usize) -> Option<usize> {
        let ws = self.count_space(pos);
        let end = &self.lexer.options.tag_block.1;
        self.match_tag_end(pos + ws, end, false, Plain::Newline)
            .map(|n| ws + n)
    }

    /// `interpolation_end`: `\s*` followed by the interpolation closer.
    pub(super) fn match_interpolation_end(&self, pos: usize) -> Option<usize> {
        let ws = self.count_space(pos);
        let end = self.lexer.options.interpolation.1.as_bytes();
        self.bytes
            .get(pos + ws..)?
            .starts_with(end)
            .then_some(ws + end.len())
    }

    /// `interpolation_start`: the opener followed by `\s*`.
    pub(super) fn match_interpolation_start(&self, pos: usize) -> Option<usize> {
        let start = self.lexer.options.interpolation.0.as_bytes();
        if start.is_empty() || !self.bytes.get(pos..)?.starts_with(start) {
            return None;
        }
        Some(start.len() + self.count_space(pos + start.len()))
    }
}
