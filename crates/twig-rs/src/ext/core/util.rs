//! Helpers shared by the native filters, functions and tests.

use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::runtime::Call;
use crate::value::{Array, Key, Value, php};

pub(crate) fn text(c: &Call<'_, '_>, v: &Value) -> Result<String, Error> {
    php::to_php_string(&c.interp.environment_access(), v).map_err(Error::from)
}

pub(crate) fn is_iterable(c: &Call<'_, '_>, v: &Value) -> bool {
    match v {
        Value::Array(_) => true,
        Value::Object(o) => c.interp.environment_access().iterate(&**o).is_some(),
        _ => false,
    }
}

/// `iterator_to_array($v, true)` for iterables (keys normalised like PHP array keys).
pub(crate) fn to_array(c: &Call<'_, '_>, v: &Value) -> Option<Array> {
    match v {
        Value::Array(a) => Some((**a).clone()),
        Value::Object(o) => {
            let pairs = c.interp.environment_access().iterate(&**o)?;
            let mut a = Array::new();
            for (k, v) in pairs {
                if let Some(k) = Key::from_value(&k) {
                    a.insert(k, v);
                }
            }
            Some(a)
        }
        _ => None,
    }
}

pub(crate) fn pairs(c: &Call<'_, '_>, v: &Value) -> Option<Vec<(Value, Value)>> {
    match v {
        Value::Array(a) => Some(a.iter().map(|(k, v)| (k.to_value(), v.clone())).collect()),
        Value::Object(o) => c.interp.environment_access().iterate(&**o),
        _ => None,
    }
}

/// `mergeTraversable()`: appends `items` to `out` like `array_merge()` without losing the ones
/// yielded under repeated integer keys.
pub(crate) fn merge_traversable(
    c: &mut Call<'_, '_>,
    out: &mut Array,
    items: Vec<(Value, Value)>,
    filter: &str,
) -> Result<(), Error> {
    let mut deprecated = false;
    for (key, value) in items {
        if !matches!(key, Value::Int(_) | Value::Str(_)) && !deprecated {
            c.interp.deprecate(Deprecation::twig(
                "3.32",
                format!(
                    "Passing a traversable that yields a key of type \"{}\" to the \"{filter}\" filter is deprecated; only integer and string keys are supported in Twig 4.0.",
                    key.type_name()
                ),
            ));
            deprecated = true;
        }
        match key {
            Value::Bool(_) | Value::Float(_) => out.push(value),
            key => match Key::from_value(&key) {
                Some(Key::Int(_)) => out.push(value),
                Some(key) => out.insert(key, value),
                None => return Err(c.error("Illegal offset type")),
            },
        }
    }
    Ok(())
}

pub(crate) fn int_arg(v: &Value) -> i64 {
    php::to_int(v)
}

pub(crate) fn s(v: String) -> Value {
    Value::from(v)
}

/// `splitIntoCharacters()` on a string that is not valid UTF-8: PHP's `/./us` match fails.
pub(crate) fn ensure_splittable(c: &Call<'_, '_>, v: &Value, name: &str) -> Result<(), Error> {
    if v.is_invalid_utf8() {
        return Err(c.error(format!(
            "Unable to split the string passed to \"{name}\" into characters: Malformed UTF-8 characters, possibly incorrectly encoded."
        )));
    }
    Ok(())
}
