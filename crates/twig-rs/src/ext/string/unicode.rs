//! Chainable Unicode string wrapper and its methods.

use super::{grapheme, split_words, title, wordwrap};
use crate::error::Error;
use crate::value::{Access, Object, Value, php};
use std::any::Any;
use std::sync::Arc;

/// A chainable string object returned by the `u` filter.
///
/// Strings are segmented by extended grapheme cluster, but construction does not normalize
/// Unicode to NFC; canonically equivalent inputs may therefore retain different byte forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnicodeString(String);

impl UnicodeString {
    fn call_known_method(&self, method: &str, args: &[Value]) -> Result<Value, Error> {
        match method {
            "truncate" => truncate_string(&self.0, args).map(string_object),
            "wordwrap" => {
                let width = args.first().map(php::to_int).unwrap_or(75).max(1) as usize;
                let break_text = string_arg(args, 1, "\n")?;
                let cut = args.get(2).map(php::truthy).unwrap_or(false);
                Ok(string_object(wordwrap(&self.0, width, &break_text, cut)))
            }
            "camel" => {
                let mut words = split_words(&self.0).into_iter();
                let mut result = words.next().unwrap_or_default().to_lowercase();
                for word in words {
                    result.push_str(&upper_first(&word.to_lowercase()));
                }
                Ok(string_object(result))
            }
            "snake" => Ok(string_object(
                split_words(&self.0)
                    .iter()
                    .map(|word| word.to_lowercase())
                    .collect::<Vec<_>>()
                    .join("_"),
            )),
            "title" => Ok(string_object(title(
                &self.0,
                args.first().is_some_and(php::truthy),
            ))),
            "upper" => Ok(string_object(self.0.to_uppercase())),
            "lower" => Ok(string_object(self.0.to_lowercase())),
            "trim" | "trimStart" | "trimEnd" => {
                trim_string(&self.0, method, args).map(string_object)
            }
            "slice" => Ok(string_object(slice_string(&self.0, args))),
            "replace" => {
                let from = string_arg(args, 0, "")?;
                let to = string_arg(args, 1, "")?;
                let replaced = if from.is_empty() {
                    self.0.clone()
                } else {
                    self.0.replace(&from, &to)
                };
                Ok(string_object(replaced))
            }
            "startsWith" | "endsWith" => {
                let value = string_arg(args, 0, "")?;
                Ok(Value::Bool(
                    !value.is_empty()
                        && if method == "startsWith" {
                            self.0.starts_with(&value)
                        } else {
                            self.0.ends_with(&value)
                        },
                ))
            }
            "containsAny" => {
                let contains = |value: &Value| {
                    value
                        .as_str()
                        .is_some_and(|needle| !needle.is_empty() && self.0.contains(needle))
                };
                Ok(Value::Bool(match args.first() {
                    Some(Value::Array(values)) => values.values().any(contains),
                    Some(value) => contains(value),
                    None => false,
                }))
            }
            "length" => Ok(Value::Int(
                i64::try_from(grapheme::count(&self.0)).unwrap_or(i64::MAX),
            )),
            "toString" => Ok(Value::from(self.0.clone())),
            _ => Err(Error::runtime("Unknown UnicodeString method.")),
        }
    }
}

impl Object for UnicodeString {
    fn type_name(&self) -> &str {
        "UnicodeString"
    }
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn to_php_string(&self) -> Option<Result<String, Error>> {
        Some(Ok(self.0.clone()))
    }
    fn has_method(&self, name: &str) -> bool {
        canonical_method(name).is_some()
    }

    fn method_params(&self, name: &str) -> Option<Vec<String>> {
        let params: &[&str] = match canonical_method(name)? {
            "truncate" => &["length", "ellipsis", "cut"],
            "wordwrap" => &["width", "break", "cut"],
            "title" => &["all_words"],
            "trim" | "trimStart" | "trimEnd" => &["chars"],
            "slice" => &["start", "length"],
            "replace" => &["from", "to"],
            "startsWith" => &["prefix"],
            "endsWith" => &["suffix"],
            "containsAny" => &["needle"],
            _ => &[],
        };
        Some(params.iter().map(|param| (*param).to_owned()).collect())
    }

    fn call_method(&self, name: &str, args: &[Value]) -> Option<Result<Value, Error>> {
        let method = canonical_method(name)?;
        Some(self.call_known_method(method, args))
    }
}

pub(super) fn string_object(value: String) -> Value {
    Value::Object(Arc::new(UnicodeString(value)))
}

fn string_arg(args: &[Value], index: usize, default: &str) -> Result<String, Error> {
    match args.get(index) {
        None => Ok(default.to_owned()),
        Some(Value::Null) | Some(Value::Bool(false)) => Ok(String::new()),
        Some(Value::Bool(true)) => Ok("1".to_owned()),
        Some(Value::Int(value)) => Ok(value.to_string()),
        Some(Value::Float(value)) => Ok(php::float_to_string(*value)),
        Some(Value::Str(value)) => Ok(value.to_string()),
        Some(Value::Markup(value)) => Ok(value.content().to_owned()),
        Some(Value::Array(_)) => Ok("Array".to_owned()),
        Some(Value::Object(value)) => match value.as_any().downcast_ref::<UnicodeString>() {
            Some(value) => Ok(value.0.clone()),
            None => Err(Error::runtime(format!(
                "Object of class {} could not be converted to string",
                value.type_name()
            ))),
        },
    }
}

fn truncate_string(value: &str, args: &[Value]) -> Result<String, Error> {
    let length = args.first().map(php::to_int).unwrap_or(0).max(0);
    let length = usize::try_from(length).unwrap_or(usize::MAX);
    let ellipsis = string_arg(args, 1, "")?;
    let cut = args.get(2).map(php::truthy).unwrap_or(true);
    let total = grapheme::count(value);
    if total <= length {
        return Ok(value.to_owned());
    }
    let ellipsis_length = grapheme::count(&ellipsis);
    let (prefix_length, suffix) = if ellipsis_length <= length {
        (length - ellipsis_length, ellipsis.as_str())
    } else {
        (length, "")
    };
    let mut end = grapheme::offset(value, prefix_length);
    if !cut {
        let next = grapheme::Graphemes::new(value).nth(prefix_length);
        if next
            .as_ref()
            .is_some_and(|range| !value[range.clone()].chars().all(char::is_whitespace))
        {
            let mut last_whitespace = None;
            for range in grapheme::Graphemes::new(&value[..end]) {
                if value[range.clone()].chars().all(char::is_whitespace) {
                    last_whitespace = Some(range.start);
                }
            }
            if let Some(offset) = last_whitespace {
                end = offset;
            }
        }
    }
    let mut result = String::with_capacity(end + suffix.len());
    result.push_str(&value[..end]);
    result.push_str(suffix);
    Ok(result)
}

fn trim_string(value: &str, method: &str, args: &[Value]) -> Result<String, Error> {
    const DEFAULT_CHARS: &str = "\0\t\n\x0b\x0c\r \u{a0}\u{feff}";
    let mask = match args.first() {
        None | Some(Value::Null) => None,
        Some(chars) => Some(php::to_php_string(&Access::open(), chars).map_err(Error::from)?),
    };
    let matches = |ch: char| mask.as_deref().unwrap_or(DEFAULT_CHARS).contains(ch);
    Ok(match method {
        "trimStart" => value.trim_start_matches(matches),
        "trimEnd" => value.trim_end_matches(matches),
        _ => value.trim_matches(matches),
    }
    .to_owned())
}

fn slice_string(value: &str, args: &[Value]) -> String {
    let count = grapheme::count(value);
    let total = count.min(i64::MAX as usize) as i64;
    let start = args.first().map(php::to_int).unwrap_or(0);
    let start = if start < 0 {
        total.saturating_add(start).max(0)
    } else {
        start.min(total)
    } as usize;
    let end = match args.get(1) {
        None | Some(Value::Null) => count,
        Some(length) => match php::to_int(length) {
            length if length < 0 => total.saturating_add(length).max(start as i64) as usize,
            length => start
                .saturating_add(usize::try_from(length).unwrap_or(usize::MAX))
                .min(count),
        },
    };
    let begin = grapheme::offset(value, start);
    value[begin..grapheme::offset(value, end.max(start).min(count))].to_owned()
}

const METHODS: &[&str] = &[
    "truncate",
    "wordwrap",
    "camel",
    "snake",
    "title",
    "upper",
    "lower",
    "trim",
    "trimStart",
    "trimEnd",
    "slice",
    "replace",
    "startsWith",
    "endsWith",
    "containsAny",
    "length",
    "toString",
];

fn canonical_method(name: &str) -> Option<&'static str> {
    METHODS
        .iter()
        .copied()
        .find(|method| method.eq_ignore_ascii_case(name))
}

fn upper_first(value: &str) -> String {
    value
        .chars()
        .next()
        .map(|ch| ch.to_uppercase().collect::<String>() + &value[ch.len_utf8()..])
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
