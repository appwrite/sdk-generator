//! `EscaperRuntime::escape($string, $strategy, $charset, $autoescape)` on template values.

use super::BUILTIN_STRATEGIES;
use crate::error::Error;
use crate::runtime::Call;
use crate::value::{Value, php};

pub(crate) fn escape_value(
    c: &Call<'_, '_>,
    value: &Value,
    strategy: &Value,
    charset: &Value,
    autoescape: &Value,
) -> Result<Value, Error> {
    let acc = c.interp.environment_access();
    let strategy = php::to_php_string(&acc, strategy).map_err(Error::from)?;
    let auto = php::truthy(autoescape);
    let runtime = c.interp.environment().escaper_runtime();
    if let Value::Object(o) = value
        && let Some(raw) = o.as_any().downcast_ref::<crate::value::InvalidUtf8>()
    {
        match strategy.as_str() {
            "js" | "css" | "html_attr" | "html_attr_relaxed" => {
                return Err(c
                    .error("The string to escape is not a valid UTF-8 string.")
                    .at_line(c.line));
            }
            // `rawurlencode()` works on bytes.
            "url" => return Ok(Value::from(percent_encode(raw.bytes()))),
            _ => {}
        }
    }
    let plain: String = match value {
        Value::Markup(m) => {
            if auto && m.is_safe_for(&strategy) {
                return Ok(value.clone());
            }
            m.content().to_owned()
        }
        Value::Str(s) => s.to_string(),
        Value::Object(o) => match acc.try_object_to_string(&**o)? {
            Some(plain) => {
                if auto && runtime.is_safe_class(o.type_name(), &o.parent_types(), &strategy) {
                    return Ok(Value::from(plain));
                }
                plain
            }
            None => {
                if BUILTIN_STRATEGIES.contains(&strategy.as_str()) {
                    return Ok(value.clone());
                }
                php::to_php_string(&acc, value).map_err(Error::from)?
            }
        },
        other => {
            if BUILTIN_STRATEGIES.contains(&strategy.as_str()) {
                return Ok(other.clone());
            }
            php::to_php_string(&acc, other).map_err(Error::from)?
        }
    };
    if plain.is_empty() {
        return Ok(Value::str(""));
    }
    let charset = match charset {
        Value::Null => c.charset().to_owned(),
        v => match php::to_php_string(&acc, v).map_err(Error::from)? {
            s if s.is_empty() => c.charset().to_owned(),
            s => s,
        },
    };
    if matches!(
        strategy.as_str(),
        "js" | "css" | "html_attr" | "html_attr_relaxed"
    ) && let Some(decoded) = crate::charset::decode_for_escape(
        c.interp.environment().charset_codec(),
        plain.as_bytes(),
        &charset,
    ) {
        let escaped = runtime
            .escape_str(&decoded, &strategy, &charset)
            .map_err(|e| e.at_line(c.line))?;
        if let Some(encoded) = crate::charset::encode_for_escape(
            c.interp.environment().charset_codec(),
            &escaped,
            &charset,
        ) {
            return Ok(Value::from(encoded));
        }
    }
    runtime
        .escape_str(&plain, &strategy, &charset)
        .map(Value::from)
        .map_err(|e| e.at_line(c.line))
}

/// `rawurlencode()` of raw bytes.
fn percent_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &b in bytes {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
