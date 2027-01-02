//! Lexer configuration (the `$options` array of `Twig\Lexer`).

/// Delimiters and whitespace-control settings (defaults are Twig's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexerOptions {
    /// Comment delimiters (default `{#` and `#}`).
    pub tag_comment: (String, String),
    /// Block delimiters (default `{%` and `%}`).
    pub tag_block: (String, String),
    /// Output delimiters (default `{{` and `}}`).
    pub tag_variable: (String, String),
    /// Whitespace-trimming modifier (`{%-`, `-%}`).
    pub whitespace_trim: String,
    /// Line-whitespace-trimming modifier (`{%~`, `~%}`).
    pub whitespace_line_trim: String,
    /// The characters `~` trims after a closing tag. PHP takes a regex
    /// character-class body here; this port takes the literal characters.
    pub whitespace_line_chars: String,
    /// String interpolation delimiters (default `#{` and `}`).
    pub interpolation: (String, String),
}

impl Default for LexerOptions {
    fn default() -> Self {
        Self {
            tag_comment: ("{#".into(), "#}".into()),
            tag_block: ("{%".into(), "%}".into()),
            tag_variable: ("{{".into(), "}}".into()),
            whitespace_trim: "-".into(),
            whitespace_line_trim: "~".into(),
            whitespace_line_chars: " \t\0\x0b".into(),
            interpolation: ("#{".into(), "}".into()),
        }
    }
}
