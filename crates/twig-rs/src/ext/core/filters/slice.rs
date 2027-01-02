use super::super::util::{int_arg, pairs, s, text, to_array};
use crate::runtime::{Natives, Params};
use crate::value::{Array, Key, Value, php};

/// Resolves PHP's `(offset, length)` pair against `len` elements.
pub(crate) fn bounds(len: usize, start: i64, length: Option<i64>) -> (usize, usize) {
    let len_i = len as i64;
    let begin = if start < 0 {
        (len_i + start).max(0)
    } else {
        start.min(len_i)
    };
    let end = match length {
        None => len_i,
        Some(l) if l < 0 => (len_i + l).max(begin),
        Some(l) => (begin + l).min(len_i),
    };
    (begin as usize, end.max(begin) as usize)
}

pub(crate) fn slice_value(
    c: &crate::runtime::Call<'_, '_>,
    item: &Value,
    start: i64,
    length: Option<i64>,
    preserve: bool,
) -> Result<Value, crate::error::Error> {
    if let Value::Object(o) = item {
        // A window counted from the start never needs an item past its end.
        if start >= 0
            && length.is_none_or(|l| l >= 0)
            && let Some(items) = c.interp.environment_access().iterate_lazy(&**o)
        {
            let window = items
                .skip(usize::try_from(start).unwrap_or(usize::MAX))
                .take(length.map_or(usize::MAX, |l| usize::try_from(l).unwrap_or(usize::MAX)));
            if !preserve {
                return Ok(Value::list(window.map(|(_, v)| v)));
            }
            let mut out = Array::new();
            for (k, v) in window {
                if let Some(k) = Key::from_value(&k) {
                    out.insert(k, v);
                }
            }
            return Ok(Value::array(out));
        }
        // Iterators may repeat keys (`SimpleXMLElement`): slice the pairs, not a keyed array.
        if !preserve && let Some(all) = pairs(c, item) {
            let (b, e) = bounds(all.len(), start, length);
            return Ok(Value::list(all[b..e].iter().map(|(_, v)| v.clone())));
        }
    }
    if let Some(arr) = to_array(c, item) {
        let (b, e) = bounds(arr.len(), start, length);
        let mut out = Array::new();
        for (k, v) in arr.iter().skip(b).take(e - b) {
            match k {
                Key::Int(_) if !preserve => out.push(v.clone()),
                _ => out.insert(k.clone(), v.clone()),
            }
        }
        return Ok(Value::array(out));
    }
    let t = text(c, item)?;
    let chars: Vec<char> = t.chars().collect();
    let (b, e) = bounds(chars.len(), start, length);
    Ok(s(chars[b..e].iter().collect()))
}

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "slice",
        Params::new()
            .req("value")
            .req("start")
            .opt("length", Value::Null)
            .opt("preserve_keys", false),
        |c, a| {
            let length = if a[2].is_null() {
                None
            } else {
                Some(int_arg(&a[2]))
            };
            slice_value(c, &a[0], int_arg(&a[1]), length, php::truthy(&a[3]))
        },
    );
}
