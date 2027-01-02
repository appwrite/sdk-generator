//! How names are cased, as the published SDKs spell them.

use std::borrow::Cow;

use php_std::{pcre, string};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::pattern;

/// `strtolower()`, which changes ASCII letters only.
pub fn lower(value: &str) -> String {
    value.to_ascii_lowercase()
}

/// `strtoupper()`, which changes ASCII letters only.
pub fn upper(value: &str) -> String {
    value.to_ascii_uppercase()
}

/// `ucfirst()`.
pub fn upper_first(value: &str) -> String {
    text(string::ucfirst(value.as_bytes()))
}

/// `lcfirst()`.
pub fn lower_first(value: &str) -> String {
    text(string::lcfirst(value.as_bytes()))
}

/// Uppercases the first letter of every word, with spaces, hyphens and
/// underscores between words.
pub fn upper_words(value: &str) -> String {
    text(string::ucwords(value.as_bytes(), b" -_"))
}

/// `camelCase`, with every run of other characters as a word boundary.
pub fn camel(value: &str) -> String {
    let words: String = value.split(|character: char| !character.is_ascii_alphanumeric()).map(upper_first).collect();
    lower_first(&words)
}

/// [`camel`] that keeps the letter under an accent.
pub fn identifier(value: &str) -> String {
    camel(&strip_accents(value))
}

/// `PascalCase`, which keeps the letter under an accent.
pub fn pascal(value: &str) -> String {
    upper_first(&identifier(value))
}

/// `kebab-case`.
pub fn kebab(value: &str) -> String {
    let value = pattern::replace(r"/(?<!^)([A-Z][a-z]|(?<=[a-z])[^a-z\s_]|(?<=[A-Z])\d)/", "-$1", value);
    let value = lower(&value).replace(['_', ' '], "-");
    pattern::replace("/-+/", "-", &value).trim_matches('-').to_owned()
}

/// Lowercase words, split before every capital and joined by `separator`.
pub fn separated(value: &str, separator: &str, boundaries: &[char]) -> String {
    let value = pattern::replace("/([a-zA-Z])(?=[A-Z])/", &format!("$1{separator}"), value);
    lower(&value).replace(boundaries, separator)
}

/// `snake_case` that keeps acronyms together.
pub fn snake(value: &str) -> String {
    words(value)
        .iter()
        .map(|word| if *word == upper(word) { lower(word) } else { lower_first(word) })
        .collect::<Vec<_>>()
        .join("_")
}

/// `snake_case` for source code, with every run of other characters as one
/// word boundary. It does not split at capitals.
pub fn underscored(value: &str) -> String {
    let value = strip_accents(value).replace('\'', "");
    let words: Vec<&str> =
        value.split(|character: char| !character.is_ascii_alphanumeric()).filter(|word| !word.is_empty()).collect();
    lower(&words.join("_"))
}

/// `UPPER_SNAKE_CASE`, as [`underscored`].
pub fn constant(value: &str) -> String {
    upper(&underscored(value))
}

/// Puts a space before every capital that follows a lowercase letter.
pub fn spaced(value: &str) -> String {
    pattern::replace("/([a-z])([A-Z])/", "$1 $2", value)
}

fn words(value: &str) -> Vec<String> {
    let boundary = b"!([A-Za-z][A-Z0-9]*(?=$|[A-Z][a-z0-9])|[A-Za-z][a-z0-9]+)!";
    let found = pcre::preg_match_all(boundary, value.as_bytes(), 0, 0).ok().and_then(|found| found.value.matches);
    let Some(pcre::Value::Array(words)) = found.as_ref().and_then(|found| found.get(&pcre::Key::Int(0))) else {
        return Vec::new();
    };
    words
        .entries()
        .iter()
        .filter_map(|(_, word)| match word {
            pcre::Value::Str(word) => Some(String::from_utf8_lossy(word).into_owned()),
            _ => None,
        })
        .collect()
}

fn strip_accents(value: &str) -> Cow<'_, str> {
    if value.is_ascii() {
        return Cow::Borrowed(value);
    }
    Cow::Owned(value.nfd().filter(|character| !is_combining_mark(*character)).collect())
}

fn text(bytes: Cow<'_, [u8]>) -> String {
    String::from_utf8_lossy(&bytes).into_owned()
}
