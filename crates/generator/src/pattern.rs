//! The regular expressions of PHP.

use php_std::pcre::{Regex, StrOrArray, Value, preg_replace};

/// `preg_replace()`.
pub fn replace(pattern: &str, replacement: &str, value: &str) -> String {
    let replaced = preg_replace(
        &StrOrArray::Str(pattern.as_bytes()),
        &StrOrArray::Str(replacement.as_bytes()),
        &StrOrArray::Str(value.as_bytes()),
        -1,
    );
    match replaced.map(|replaced| replaced.value.result) {
        Ok(Value::Str(bytes)) => String::from_utf8_lossy(&bytes).into_owned(),
        _ => String::new(),
    }
}

/// `preg_match()`.
pub fn matches(pattern: &str, value: &str) -> bool {
    Regex::compiled(pattern.as_bytes()).is_ok_and(|regex| regex.is_match(value.as_bytes()))
}

/// The `N` groups of the first match of `preg_match()`.
pub fn captures<const N: usize>(pattern: &str, value: &str) -> Option<[String; N]> {
    let regex = Regex::compiled(pattern.as_bytes()).ok()?;
    let groups = regex.captures(value.as_bytes())?;
    Some(std::array::from_fn(|index| String::from_utf8_lossy(groups.get(index + 1).unwrap_or_default()).into_owned()))
}
