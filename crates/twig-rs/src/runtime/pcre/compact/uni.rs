//! Character predicates built on `core`'s char tables instead of `regex-syntax` tables (size).
//!
//! `\d` is exact; `\w` omits a few obscure marks and case folding is simple case mapping, so a
//! few rare code points differ from `fancy-regex`. `\p{..}`: only `L Lu Ll N Nd Han`.

use super::ast::Kind;

/// Starts of the Unicode decimal-digit runs (`Nd`); every run is ten digits long, except
/// the 50 mathematical digits at U+1D7CE.
const DIGIT_STARTS: &[u32] = &[
    0x30, 0x660, 0x6F0, 0x7C0, 0x966, 0x9E6, 0xA66, 0xAE6, 0xB66, 0xBE6, 0xC66, 0xCE6, 0xD66,
    0xDE6, 0xE50, 0xED0, 0xF20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0, 0x1A80, 0x1A90,
    0x1B50, 0x1BB0, 0x1C40, 0x1C50, 0xA620, 0xA8D0, 0xA900, 0xA9D0, 0xA9F0, 0xAA50, 0xABF0, 0xFF10,
    0x104A0, 0x10D30, 0x10D40, 0x11066, 0x110F0, 0x11136, 0x111D0, 0x112F0, 0x11450, 0x114D0,
    0x11650, 0x116C0, 0x11730, 0x118E0, 0x11950, 0x11BF0, 0x11C50, 0x11D50, 0x11DA0, 0x11F50,
    0x16130, 0x16A60, 0x16AC0, 0x16B50, 0x16D70, 0x1D7CE, 0x1E140, 0x1E2F0, 0x1E4F0, 0x1E5F0,
    0x1E950, 0x1FBF0,
];

/// Combining-mark blocks and connector punctuation counted as word characters.
const WORD_EXTRA: &[(u32, u32)] = &[
    (0x300, 0x36F),
    (0x1AB0, 0x1AFF),
    (0x1DC0, 0x1DFF),
    (0x200C, 0x200D),
    (0x203F, 0x2040),
    (0x2054, 0x2054),
    (0x20D0, 0x20FF),
    (0xFE20, 0xFE2F),
    (0xFE33, 0xFE34),
    (0xFE4D, 0xFE4F),
    (0xFF3F, 0xFF3F),
];

const HAN: &[(u32, u32)] = &[
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0x16FE2, 0x16FE3),
    (0x16FF0, 0x16FF1),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2EE5D),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x323AF),
];

fn in_ranges(c: char, ranges: &[(u32, u32)]) -> bool {
    let c = c as u32;
    ranges.iter().any(|&(a, b)| a <= c && c <= b)
}

pub(super) fn is_digit(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_digit();
    }
    let n = c as u32;
    DIGIT_STARTS.iter().any(|&s| {
        let len = if s == 0x1D7CE { 50 } else { 10 };
        n >= s && n < s + len
    })
}

pub(super) fn is_word(c: char) -> bool {
    if c.is_ascii() {
        return c.is_ascii_alphanumeric() || c == '_';
    }
    c.is_alphabetic() || is_digit(c) || in_ranges(c, WORD_EXTRA)
}

pub(super) fn has(kind: Kind, c: char) -> bool {
    match kind {
        Kind::Digit => is_digit(c),
        Kind::Word => is_word(c),
        Kind::Space => c.is_whitespace(),
        Kind::HSpace => matches!(
            c,
            '\t' | ' ' | '\u{A0}' | '\u{1680}' | '\u{180E}' | '\u{2000}'
                ..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}'
        ),
        Kind::VSpace => matches!(
            c,
            '\n' | '\u{B}' | '\u{C}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
        ),
        Kind::Letter => c.is_alphabetic(),
        Kind::Upper => c.is_uppercase(),
        Kind::Lower => c.is_lowercase(),
        Kind::Number => c.is_numeric(),
        Kind::Han => in_ranges(c, HAN),
    }
}

pub(super) fn lower1(c: char) -> char {
    let mut it = c.to_lowercase();
    match (it.next(), it.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

pub(super) fn upper1(c: char) -> char {
    let mut it = c.to_uppercase();
    match (it.next(), it.next()) {
        (Some(l), None) => l,
        _ => c,
    }
}

/// Case-insensitive comparison key: simple upper then lower mapping.
pub(super) fn canon(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    lower1(upper1(c))
}
