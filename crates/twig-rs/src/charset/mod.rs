//! Charset handling at engine boundaries.
//!
//! Template sources are decoded when loaded and rendered text is encoded at the output boundary.
//! `twig-rs` includes UTF-8 support; an optional codec crate can provide additional charsets.

use crate::error::Error;
use crate::sync::MaybeSendSync;

/// What to emit for a character the target charset cannot represent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unmappable {
    /// An HTML numeric character reference such as `&#26085;` (the default: output is HTML).
    #[default]
    HtmlReference,
    /// A literal `?`, like `mb_convert_encoding()`.
    QuestionMark,
}

/// Converts template and output text at the charset boundaries.
pub trait CharsetCodec: MaybeSendSync {
    /// Whether `charset` identifies UTF-8.
    fn is_utf8(&self, charset: &str) -> bool;

    /// Decodes template bytes; a BOM may override `charset`.
    fn decode_source(&self, bytes: &[u8], charset: &str, name: &str) -> Result<String, Error>;

    /// Encodes rendered text to `charset`.
    fn encode_output(
        &self,
        text: &str,
        charset: &str,
        policy: Unmappable,
    ) -> Result<Vec<u8>, Error>;

    /// Decodes bytes for a charset-aware escaper; UTF-8 and unknown labels return `None`.
    fn decode_for_escape(&self, bytes: &[u8], charset: &str) -> Option<String>;

    /// Re-encodes an escaped result; UTF-8 returns `None`.
    fn encode_for_escape(&self, text: &str, charset: &str) -> Option<String>;
}

fn is_utf8(charset: &str) -> bool {
    charset.eq_ignore_ascii_case("utf-8") || charset.eq_ignore_ascii_case("utf8")
}

fn unknown(charset: &str) -> Error {
    Error::runtime(format!("The charset \"{charset}\" is not supported."))
}

/// Decodes template bytes: a BOM wins over `charset`; malformed UTF-8 is a `LoaderError`.
pub fn decode_source(
    codec: Option<&dyn CharsetCodec>,
    bytes: &[u8],
    charset: &str,
    name: &str,
) -> Result<String, Error> {
    if let Some(codec) = codec {
        return codec.decode_source(bytes, charset, name);
    }
    if !is_utf8(charset) {
        return Err(unknown(charset));
    }
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    std::str::from_utf8(body)
        .map(str::to_owned)
        .map_err(|error| {
            Error::loader(format!(
                "Template \"{name}\" is not valid UTF-8: malformed input at byte {}.",
                error.valid_up_to()
            ))
        })
}

/// Encodes rendered text to `charset` for `render_bytes()`.
pub fn encode_output(
    codec: Option<&dyn CharsetCodec>,
    text: &str,
    charset: &str,
    policy: Unmappable,
) -> Result<Vec<u8>, Error> {
    if is_utf8(charset) {
        return Ok(text.as_bytes().to_vec());
    }
    if let Some(codec) = codec {
        return codec.encode_output(text, charset, policy);
    }
    Err(unknown(charset))
}

/// Encodes rendered text to `charset`, reusing its allocation when UTF-8 is used.
pub fn encode_output_owned(
    codec: Option<&dyn CharsetCodec>,
    text: String,
    charset: &str,
    policy: Unmappable,
) -> Result<Vec<u8>, Error> {
    if is_utf8(charset) {
        return Ok(text.into_bytes());
    }
    if let Some(codec) = codec {
        // A codec knows more UTF-8 labels than the two built-in spellings.
        if codec.is_utf8(charset) {
            return Ok(text.into_bytes());
        }
        return codec.encode_output(&text, charset, policy);
    }
    Err(unknown(charset))
}

pub(crate) fn decode_for_escape(
    codec: Option<&dyn CharsetCodec>,
    bytes: &[u8],
    charset: &str,
) -> Option<String> {
    if is_utf8(charset) {
        return None;
    }
    codec.and_then(|codec| codec.decode_for_escape(bytes, charset))
}

pub(crate) fn encode_for_escape(
    codec: Option<&dyn CharsetCodec>,
    text: &str,
    charset: &str,
) -> Option<String> {
    if is_utf8(charset) {
        return None;
    }
    codec.and_then(|codec| codec.encode_for_escape(text, charset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_fallback_decodes_bom_and_rejects_malformed_input() {
        assert_eq!(
            decode_source(None, b"\xEF\xBB\xBFabc", "utf8", "t")
                .ok()
                .as_deref(),
            Some("abc")
        );
        let error = decode_source(None, b"ab\xFFcd", "UTF-8", "t.twig")
            .err()
            .map(|error| error.to_string());
        assert_eq!(
            error.as_deref(),
            Some("Template \"t.twig\" is not valid UTF-8: malformed input at byte 2.")
        );
    }

    #[test]
    fn utf8_fallback_encodes_and_rejects_other_charsets() {
        assert_eq!(
            encode_output(None, "é", "UTF-8", Unmappable::HtmlReference).ok(),
            Some("é".as_bytes().to_vec())
        );
        assert!(encode_output(None, "é", "GBK", Unmappable::QuestionMark).is_err());
        assert!(decode_source(None, b"x", "GBK", "t").is_err());
    }
}
