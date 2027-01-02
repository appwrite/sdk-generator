//! The `url` strategy: `rawurlencode()`.

use std::fmt::Write;

/// RFC 3986 percent-encoding: only `A-Za-z0-9-_.~` stay.
pub fn escape_url(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_encodes_bytes() {
        assert_eq!(escape_url("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(escape_url("a b/c?d=é"), "a%20b%2Fc%3Fd%3D%C3%A9");
        assert_eq!(escape_url("+"), "%2B");
    }
}
