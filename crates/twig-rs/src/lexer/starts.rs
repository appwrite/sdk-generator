//! Finding the tag starts (`lex_tokens_start` + `preg_match_all`).

use super::Lexer;

/// Which delimiter a tag start matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StartKind {
    Variable,
    Block,
    /// `{##`
    DocComment,
    Comment,
}

/// The optional whitespace-control character after a tag start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trim {
    None,
    /// `-`
    Whitespace,
    /// `~`
    Line,
}

/// One match of the tag-start regex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Start {
    pub pos: usize,
    /// Length of the whole match, including the trim character.
    pub len: usize,
    pub kind: StartKind,
    pub trim: Trim,
}

impl Lexer {
    /// First bytes of all tag starts, for quick rejection.
    pub(super) fn start_bytes(options: &super::LexerOptions) -> [bool; 256] {
        let mut set = [false; 256];
        for d in [
            &options.tag_variable.0,
            &options.tag_block.0,
            &options.tag_comment.0,
        ] {
            if let Some(&b) = d.as_bytes().first() {
                set[b as usize] = true;
            }
        }
        set
    }

    /// Non-overlapping, left-to-right scan, like `preg_match_all` with `lex_tokens_start`.
    pub(super) fn find_starts(&self, bytes: &[u8]) -> Vec<Start> {
        let mut starts = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if self.start_bytes[bytes[i] as usize]
                && let Some(start) = self.start_at(bytes, i)
            {
                i += start.len.max(1);
                starts.push(start);
                continue;
            }
            i += 1;
        }
        starts
    }

    fn start_at(&self, bytes: &[u8], pos: usize) -> Option<Start> {
        let o = &self.options;
        let rest = bytes.get(pos..)?;
        let comment_doc = [o.tag_comment.0.as_str(), "#"].concat();
        // `{##` must not be followed by the rest of the comment end ("{##}" is an empty comment).
        let doc_allowed = |len: usize| match o.tag_comment.1.strip_prefix('#') {
            Some(tail) => !bytes
                .get(pos + len..)
                .is_some_and(|r| r.starts_with(tail.as_bytes())),
            None => true,
        };
        let (kind, len) = if starts_with(rest, &o.tag_variable.0) {
            (StartKind::Variable, o.tag_variable.0.len())
        } else if starts_with(rest, &o.tag_block.0) {
            (StartKind::Block, o.tag_block.0.len())
        } else if starts_with(rest, &comment_doc) && doc_allowed(comment_doc.len()) {
            (StartKind::DocComment, comment_doc.len())
        } else if starts_with(rest, &o.tag_comment.0) {
            (StartKind::Comment, o.tag_comment.0.len())
        } else {
            return None;
        };
        let after = rest.get(len..).unwrap_or(&[]);
        let (trim, trim_len) = if starts_with(after, &o.whitespace_trim) {
            (Trim::Whitespace, o.whitespace_trim.len())
        } else if starts_with(after, &o.whitespace_line_trim) {
            (Trim::Line, o.whitespace_line_trim.len())
        } else {
            (Trim::None, 0)
        };
        Some(Start {
            pos,
            len: len + trim_len,
            kind,
            trim,
        })
    }
}

fn starts_with(haystack: &[u8], needle: &str) -> bool {
    !needle.is_empty() && haystack.starts_with(needle.as_bytes())
}
