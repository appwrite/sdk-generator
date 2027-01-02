//! Comments: `{# #}`, documentation comments `{## #}` and inline `#` comments.

use super::states::Run;
use super::whitespace::Plain;
use crate::error::Error;

impl Run<'_> {
    /// `lexComment()`: skips to the closing delimiter of a block comment.
    pub(super) fn lex_comment(&mut self, is_documentation: bool) -> Result<(), Error> {
        let end = &self.lexer.options.tag_comment.1;
        let found = (self.cursor..=self.end).find_map(|pos| {
            self.match_tag_end(pos, end, is_documentation, Plain::Newline)
                .map(|len| (pos, len))
        });
        let Some((pos, len)) = found else {
            return Err(self.syntax_error("Unclosed comment.".into(), self.line, None));
        };
        let comment = self.slice(self.cursor, pos);
        if is_documentation {
            // support a symmetric "##}" closing marker
            let documentation = comment.strip_suffix('#').unwrap_or(comment);
            self.add_documentation(documentation);
        }
        self.advance_to(pos + len);
        Ok(())
    }

    /// `REGEX_RAW_INLINE_COMMENT` (`#[^\r\n]*`) at the cursor, as the match length.
    pub(super) fn match_inline_comment(&self) -> Option<usize> {
        let rest = self.bytes.get(self.cursor..)?;
        if rest.first() != Some(&b'#') {
            return None;
        }
        Some(
            rest.iter()
                .take_while(|&&b| b != b'\r' && b != b'\n')
                .count(),
        )
    }

    /// Consumes an inline comment; `##` comments become documentation.
    pub(super) fn lex_inline_comment(&mut self, len: usize) {
        let comment = self.slice(self.cursor, self.cursor + len);
        if let Some(doc) = comment.strip_prefix("##") {
            self.add_documentation(doc);
        }
        self.advance_by(len);
    }
}
