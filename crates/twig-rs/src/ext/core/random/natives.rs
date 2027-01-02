use super::super::util::{ensure_splittable, pairs, text};
use super::rand_range;
use crate::error::Error;
use crate::runtime::{Call, Natives, Params};
use crate::value::{Array, Value, php};

fn php_error(c: &Call<'_, '_>, message: &str) -> Error {
    c.error(format!(
        "An exception has been thrown during the rendering of a template (\"{message}\")."
    ))
}

fn mt_rand(c: &Call<'_, '_>, min: i64, max: i64) -> Result<i64, Error> {
    if max < min {
        return Err(php_error(
            c,
            "mt_rand(): Argument #2 ($max) must be greater than or equal to argument #1 ($min)",
        ));
    }
    let rng = c.interp.environment().core_config().rng.clone();
    Ok(rand_range(&mut || rng(), min, max))
}

/// `preg_match_all('/./us', $string)` with `[''] ` for the empty string.
pub(crate) fn split_characters(s: &str) -> Vec<String> {
    if s.is_empty() {
        return vec![String::new()];
    }
    s.chars().map(String::from).collect()
}

fn random(c: &mut Call<'_, '_>, a: Vec<Value>) -> Result<Value, Error> {
    let (values, max) = (&a[0], &a[1]);
    match values {
        Value::Null => {
            if max.is_null() {
                let rng = c.interp.environment().core_config().rng.clone();
                return Ok(Value::Int(i64::from(rng() >> 1)));
            }
            Ok(Value::Int(mt_rand(c, 0, php::to_int(max))?))
        }
        Value::Int(_) | Value::Float(_) => {
            let v = php::to_int(values);
            let (min, max) = if max.is_null() {
                if v < 0 { (v, 0) } else { (0, v) }
            } else {
                (v, php::to_int(max))
            };
            Ok(Value::Int(mt_rand(c, min, max)?))
        }
        _ => {
            if values.is_invalid_utf8() {
                ensure_splittable(c, values, "random")?;
            }
            let items: Vec<Value> = match values {
                Value::Str(_) | Value::Markup(_) => {
                    let s = text(c, values)?;
                    if s.is_empty() {
                        return Ok(Value::str(""));
                    }
                    split_characters(&s).into_iter().map(Value::from).collect()
                }
                other => match pairs(c, other) {
                    Some(p) => p.into_iter().map(|(_, v)| v).collect(),
                    None => return Ok(values.clone()),
                },
            };
            if items.is_empty() {
                return Err(c.error(
                    "The \"random\" function cannot pick from an empty sequence or mapping.",
                ));
            }
            let idx = mt_rand(c, 0, items.len() as i64 - 1)?;
            Ok(items.into_iter().nth(idx as usize).unwrap_or(Value::Null))
        }
    }
}

/// `shuffle()` from the end like `php_array_data_shuffle()`.
fn shuffle_vec<T>(c: &Call<'_, '_>, items: &mut [T]) -> Result<(), Error> {
    let mut left = items.len();
    while left > 1 {
        left -= 1;
        let idx = mt_rand(c, 0, left as i64)? as usize;
        if idx != left {
            items.swap(left, idx);
        }
    }
    Ok(())
}

pub(in crate::ext::core) fn register(n: &mut Natives) {
    n.function(
        "random",
        Params::new()
            .opt("values", Value::Null)
            .opt("max", Value::Null),
        random,
    );
    n.filter("shuffle", Params::new().req("item"), |c, a| match &a[0] {
        v if v.is_invalid_utf8() => ensure_splittable(c, v, "shuffle").map(|()| Value::Null),
        Value::Str(_) | Value::Markup(_) => {
            let s = text(c, &a[0])?;
            let mut chars = split_characters(&s);
            shuffle_vec(c, &mut chars)?;
            Ok(Value::from(chars.concat()))
        }
        other => match pairs(c, other) {
            Some(p) => {
                let mut items: Vec<Value> = p.into_iter().map(|(_, v)| v).collect();
                shuffle_vec(c, &mut items)?;
                Ok(Value::array(Array::from_list(items)))
            }
            None => Ok(other.clone()),
        },
    });
}
