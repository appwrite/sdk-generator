use super::super::util::{s, text};
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(crate) fn rawurlencode(input: &str) -> String {
    let mut out = String::new();
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn query(
    c: &crate::runtime::Call<'_, '_>,
    prefix: &str,
    v: &Value,
    out: &mut Vec<String>,
) -> Result<(), crate::error::Error> {
    match v {
        Value::Array(a) => {
            for (k, val) in a.iter() {
                let key = if prefix.is_empty() {
                    rawurlencode(&k.to_string())
                } else {
                    format!("{prefix}%5B{}%5D", rawurlencode(&k.to_string()))
                };
                query(c, &key, val, out)?;
            }
        }
        Value::Null => {}
        Value::Bool(b) => out.push(format!("{prefix}={}", u8::from(*b))),
        other => out.push(format!("{prefix}={}", rawurlencode(&text(c, other)?))),
    }
    Ok(())
}

/// `url_encode`: `rawurlencode`, or `http_build_query(RFC3986)` for arrays.
pub(super) fn register(n: &mut Natives) {
    n.filter("url_encode", Params::new().req("value"), |c, a| {
        if let Value::Array(_) = &a[0] {
            let mut parts = Vec::new();
            query(c, "", &a[0], &mut parts)?;
            return Ok(s(parts.join("&")));
        }
        Ok(s(rawurlencode(&text(c, &a[0])?)))
    });
}
