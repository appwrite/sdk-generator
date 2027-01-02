//! Small helpers shared by the parser modules.

/// `preg_match(Lexer::REGEX_NAME, $s)` anchored at both ends: a valid name.
pub fn is_name(s: &str) -> bool {
    let mut bytes = s.bytes();
    match bytes.next() {
        Some(b) if b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f => {}
        _ => return false,
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_' || b >= 0x7f)
}

/// Like [`is_name`] but only requires the *prefix* of `s` to be a name
/// (`preg_match(REGEX_NAME, $s)` without the full-match comparison).
pub fn starts_with_name(s: &str) -> bool {
    matches!(s.bytes().next(), Some(b) if b.is_ascii_alphabetic() || b == b'_' || b >= 0x7f)
}
