//! The built-in slugger behind the `slug` filter: Symfony's `AsciiSlugger`, step by step, for
//! Latin, Cyrillic, Greek, Georgian, Armenian, Hebrew and Arabic text.
//!
//! `AsciiSlugger::slug` turns the text into ASCII with `UnicodeString::ascii` and then puts
//! the separator between the runs of letters and digits. `ascii` works through a list of
//! rules (NFD, the transliterator of the locale, a Latin table, ICU's `Any-Latin`, NFKD,
//! mark removal, `iconv`), one per round, for as long as a non-ASCII character is left, and
//! each round only sees the text from one character before the first non-ASCII one. This
//! file keeps that loop as it is, because the context rules of the transliterators depend on
//! it. The transliterators themselves are ICU's rule files, run by [`translit`].
//!
//! Other scripts (Han, Hangul, kana, Thai, the Indic scripts and more) have no rules here
//! and become separators, where upstream transliterates them.
//!
//! Upstream removes marks and finds lowercase letters with `preg`, whose PCRE2 knows an older
//! Unicode than ICU does; the two sets here follow PCRE2.

use super::translit::{self, Data};

/// One rule of `UnicodeString::ascii`.
#[derive(Clone, Copy)]
enum Step {
    Decompose,
    German,
    Icu(&'static str),
    Nothing,
    LatinAscii,
    AnyLatin,
    CompatibilityDecompose,
    RemoveMarks,
}

pub(super) fn slugify(value: &str, separator: &str, locale: Option<&str>) -> String {
    let locale = locale.filter(|locale| !locale.is_empty());
    let mut ascii = to_ascii(value, locale);
    if locale.is_some_and(|locale| locale == "en" || parent(locale).as_deref() == Some("en")) {
        ascii = ascii.replace('@', " at ").replace('&', " and ");
    }
    let mut joined = String::with_capacity(ascii.len());
    let mut in_gap = false;
    for ch in ascii.chars() {
        if ch.is_ascii_alphanumeric() {
            joined.push(ch);
            in_gap = false;
        } else if !in_gap {
            joined.push_str(separator);
            in_gap = true;
        }
    }
    trim(&joined, separator).to_owned()
}

/// `getParentLocale`: the locale without its last subtag.
fn parent(locale: &str) -> Option<String> {
    let normalized = locale.replace('-', "_");
    let cut = normalized.rfind('_')?;
    locale.get(..cut).map(str::to_owned)
}

/// The rule `AsciiSlugger` adds for `locale`.
fn locale_step(locale: Option<&str>) -> Option<Step> {
    let locale = locale?;
    if locale == "de" || locale.starts_with("de_") || locale.starts_with("de-") {
        return Some(Step::German);
    }
    let normalized = locale.replace('-', "_");
    if let Some(step) = transliterator(&normalized) {
        return Some(step);
    }
    let cut = normalized.rfind('_')?;
    transliterator(normalized.get(..cut)?)
}

/// `LOCALE_TO_TRANSLITERATOR_ID`, with `/BGN` where ICU has that variant. The entries for
/// scripts without rules here still take their turn in the list and change nothing.
fn transliterator(locale: &str) -> Option<Step> {
    Some(match locale {
        "az" => Step::Icu("Azerbaijani-Latin/BGN"),
        "be" => Step::Icu("Belarusian-Latin/BGN"),
        "bg" => Step::Icu("Bulgarian-Latin/BGN"),
        "el" => Step::Icu("Greek-Latin/BGN"),
        "kk" => Step::Icu("Kazakh-Latin/BGN"),
        "ky" => Step::Icu("Kirghiz-Latin/BGN"),
        "mk" => Step::Icu("Macedonian-Latin/BGN"),
        "mn" => Step::Icu("Mongolian-Latin/BGN"),
        "ru" => Step::Icu("Russian-Latin/BGN"),
        "sr" | "sr_Cyrl" => Step::Icu("Serbian-Latin/BGN"),
        "tk" => Step::Icu("Turkmen-Latin/BGN"),
        "uk" => Step::Icu("Ukrainian-Latin/BGN"),
        "uz" => Step::Icu("Uzbek-Latin/BGN"),
        "ar" => Step::Icu("Arabic-Latin/BGN"),
        "fa" => Step::Icu("Persian-Latin/BGN"),
        "he" => Step::Icu("Hebrew-Latin/BGN"),
        "hy" => Step::Icu("Armenian-Latin/BGN"),
        "ka" => Step::Icu("Georgian-Latin/BGN"),
        "ps" => Step::Icu("Pashto-Latin/BGN"),
        "de" => Step::German,
        "am" | "bn" | "ko" | "or" | "th" | "zh" => Step::Nothing,
        _ => return None,
    })
}

/// `UnicodeString::ascii`.
fn to_ascii(value: &str, locale: Option<&str>) -> String {
    if value.is_ascii() {
        return value.to_owned();
    }
    let data = translit::data();
    let steps = [
        Some(Step::Decompose),
        locale_step(locale),
        Some(Step::LatinAscii),
        Some(Step::AnyLatin),
        Some(Step::CompatibilityDecompose),
        Some(Step::RemoveMarks),
    ];
    let mut steps = steps.into_iter().flatten();
    let mut result = String::with_capacity(value.len());
    let mut text: Vec<char> = value.chars().collect();
    loop {
        let ascii_prefix = text.iter().take_while(|ch| ch.is_ascii()).count();
        if ascii_prefix == text.len() {
            break;
        }
        // All but one character of the ASCII prefix are done.
        if ascii_prefix > 1 {
            result.extend(text.drain(..ascii_prefix - 1));
        }
        match steps.next() {
            Some(Step::Decompose) => text = translit::nfd(data, &text),
            Some(Step::German) => german(data, &mut text),
            Some(Step::Icu(name)) => {
                if let Some(transform) = data.transform(name) {
                    let mut buffer = translit::Text::new(text);
                    let limit = buffer.len();
                    translit::transliterate(data, transform, &mut buffer, 0, limit);
                    text = buffer.into_chars();
                }
            }
            Some(Step::Nothing) => {}
            Some(Step::LatinAscii) => text = replace_each(&text, |ch| data.latin_ascii(ch)),
            Some(Step::AnyLatin) => {
                let mut buffer = translit::Text::new(text);
                translit::any_latin(data, &mut buffer);
                text = buffer.into_chars();
            }
            Some(Step::CompatibilityDecompose) => text = translit::nfkd(data, &text),
            Some(Step::RemoveMarks) => text.retain(|&ch| !data.is_nonspacing_mark(ch)),
            // What is left goes through iconv, which answers `?` when it knows nothing.
            None => {
                text = replace_each(&text, |ch| {
                    (!ch.is_ascii()).then(|| data.iconv(ch).unwrap_or(&['?']))
                });
            }
        }
    }
    result.extend(text);
    result
}

fn replace_each<'a>(text: &[char], with: impl Fn(char) -> Option<&'a [char]>) -> Vec<char> {
    let mut result = Vec::with_capacity(text.len());
    for &ch in text {
        match with(ch) {
            Some(replacement) => result.extend_from_slice(replacement),
            None => result.push(ch),
        }
    }
    result
}

/// Symfony's `de-ASCII`: a, o and u with a diaeresis become ae, oe and ue; a capital takes a
/// small e before a lowercase letter and a capital E otherwise.
fn german(data: &Data, text: &mut Vec<char>) {
    const DIAERESIS: char = '\u{308}';
    let mut result = Vec::with_capacity(text.len() + 4);
    let mut index = 0;
    while let Some(&ch) = text.get(index) {
        index += 1;
        result.push(ch);
        if text.get(index) != Some(&DIAERESIS) {
            continue;
        }
        let e = match ch {
            'a' | 'o' | 'u' => 'e',
            'A' | 'O' | 'U' => {
                let before_lowercase = text
                    .get(index + 1)
                    .is_some_and(|&next| data.is_lowercase_letter(next));
                if before_lowercase { 'e' } else { 'E' }
            }
            _ => continue,
        };
        result.push(e);
        index += 1;
    }
    *text = result;
}

/// `UnicodeString::trim` with the separator as its character list: every character of the
/// separator is trimmed, and `a..z` in it is a range.
fn trim<'a>(value: &'a str, separator: &str) -> &'a str {
    let chars: Vec<char> = separator.chars().collect();
    let mut singles = Vec::new();
    let mut ranges = Vec::new();
    let mut index = 0;
    while let Some(&ch) = chars.get(index) {
        if chars.get(index + 1) == Some(&'.')
            && chars.get(index + 2) == Some(&'.')
            && let Some(&end) = chars.get(index + 3)
        {
            ranges.push((ch.min(end), ch.max(end)));
            index += 4;
        } else {
            singles.push(ch);
            index += 1;
        }
    }
    value.trim_matches(|ch: char| {
        singles.contains(&ch) || ranges.iter().any(|&(low, high)| low <= ch && ch <= high)
    })
}
