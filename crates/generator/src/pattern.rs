//! The regular expressions of PHP.

use php_std::pcre::Regex;

/// `preg_match()`.
pub fn matches(pattern: &str, value: &str) -> bool {
    Regex::compiled(pattern.as_bytes()).is_ok_and(|regex| regex.is_match(value.as_bytes()))
}
