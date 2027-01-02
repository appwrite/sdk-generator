use super::super::util::s;
use crate::runtime::{Natives, Params};
use crate::value::php::{self, float_repr};
use crate::value::{Key, Value};

const HEX_TAG: i64 = 1;
const HEX_AMP: i64 = 2;
const HEX_APOS: i64 = 4;
const HEX_QUOT: i64 = 8;
const FORCE_OBJECT: i64 = 16;
const UNESCAPED_SLASHES: i64 = 64;
const PRETTY: i64 = 128;
const UNESCAPED_UNICODE: i64 = 256;
const ZERO_FRACTION: i64 = 1024;
const UNESCAPED_LINE_TERMINATORS: i64 = 2048;

fn string(out: &mut String, v: &str, o: i64) {
    out.push('"');
    for ch in v.chars() {
        match ch {
            '"' if o & HEX_QUOT != 0 => out.push_str("\\u0022"),
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '/' if o & UNESCAPED_SLASHES == 0 => out.push_str("\\/"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            '<' if o & HEX_TAG != 0 => out.push_str("\\u003C"),
            '>' if o & HEX_TAG != 0 => out.push_str("\\u003E"),
            '&' if o & HEX_AMP != 0 => out.push_str("\\u0026"),
            '\'' if o & HEX_APOS != 0 => out.push_str("\\u0027"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c @ ('\u{2028}' | '\u{2029}')
                if o & UNESCAPED_UNICODE != 0 && o & UNESCAPED_LINE_TERMINATORS == 0 =>
            {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c if (c as u32) > 0x7f && o & UNESCAPED_UNICODE == 0 => {
                let mut buf = [0u16; 2];
                for u in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{u:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn encode(out: &mut String, v: &Value, o: i64, depth: usize, max_depth: usize) -> bool {
    let nl = |out: &mut String, d: usize| {
        if o & PRETTY != 0 {
            out.push('\n');
            out.push_str(&"    ".repeat(d));
        }
    };
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => out.push_str(&i.to_string()),
        Value::Float(f) => {
            let r = float_repr(*f, o & ZERO_FRACTION != 0).replace('E', "e");
            out.push_str(&r);
        }
        Value::Str(x) => string(out, x, o),
        Value::Markup(m) => string(out, m.content(), o),
        Value::Array(a) => {
            let Some(array_depth) = depth.checked_add(1) else {
                return false;
            };
            if array_depth > max_depth {
                return false;
            }
            let as_list = a.is_list() && o & FORCE_OBJECT == 0;
            if a.is_empty() {
                out.push_str(if as_list { "[]" } else { "{}" });
                return true;
            }
            out.push(if as_list { '[' } else { '{' });
            for (i, (k, val)) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                nl(out, array_depth);
                if !as_list {
                    match k {
                        Key::Int(n) => string(out, &n.to_string(), o),
                        Key::Str(x) => string(out, x, o),
                    }
                    out.push_str(if o & PRETTY != 0 { ": " } else { ":" });
                }
                if !encode(out, val, o, array_depth, max_depth) {
                    return false;
                }
            }
            nl(out, depth);
            out.push(if as_list { ']' } else { '}' });
        }
        Value::Object(_) => out.push_str("{}"),
    }
    true
}

fn encode_value(v: &Value, options: i64, max_depth: usize) -> Value {
    let mut out = String::new();
    if encode(&mut out, v, options, 0, max_depth) {
        s(out)
    } else {
        Value::Bool(false)
    }
}

/// `json_encode` with the common option flags.
pub(super) fn register(n: &mut Natives) {
    n.filter(
        "json_encode",
        Params::new().req("value").opt("flags", 0).opt("depth", 512),
        |_, a| {
            let max_depth = php::to_int(&a[2]).max(0) as usize;
            Ok(encode_value(&a[0], php::to_int(&a[1]), max_depth))
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_false_when_array_depth_exceeds_limit() {
        let nested = Value::list([Value::list([Value::Int(1)])]);
        assert_eq!(encode_value(&nested, 0, 1), Value::Bool(false));
    }
}
