use super::super::util::{s, text};
use crate::runtime::{Natives, Params};
use crate::value::Value;
use std::sync::Arc;

const DEFAULT_MASK: &str = " \t\n\r\0\u{0b}";

fn expand(mask: &str) -> Vec<char> {
    let chars: Vec<char> = mask.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if i + 3 < chars.len()
            && chars[i + 1] == '.'
            && chars[i + 2] == '.'
            && chars[i + 3] >= chars[i]
        {
            let (lo, hi) = (chars[i] as u32, chars[i + 3] as u32);
            out.extend((lo..=hi).filter_map(char::from_u32));
            i += 4;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "trim",
        Params::new()
            .req("value")
            .opt("character_mask", Value::Null)
            .opt("side", "both"),
        |c, a| {
            let t = text(c, &a[0])?;
            let default = a[1].is_null();
            let mask = if default {
                DEFAULT_MASK.to_owned()
            } else {
                text(c, &a[1])?
            };
            let set = expand(&mask);
            let side = text(c, &a[2])?;
            let f = |ch: char| set.contains(&ch);
            let r = match side.as_str() {
                "both" => t.trim_matches(f),
                "left" => t.trim_start_matches(f),
                "right" => t.trim_end_matches(f),
                _ => return Err(c.error("Trimming side must be \"left\", \"right\" or \"both\".")),
            };
            if let (Value::Markup(m), true) = (&a[0], default) {
                return Ok(Value::Markup(Arc::new(m.with_content(r))));
            }
            Ok(s(r.to_owned()))
        },
    );
}
