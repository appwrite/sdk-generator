use super::super::util::{ensure_splittable, int_arg, text};
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "split",
        Params::new()
            .req("value")
            .req("delimiter")
            .opt("limit", Value::Null),
        |c, a| {
            let v = text(c, &a[0])?;
            let d = text(c, &a[1])?;
            if d.is_empty() {
                ensure_splittable(c, &a[0], "split")?;
            }
            let limit = if a[2].is_null() {
                None
            } else {
                Some(int_arg(&a[2]))
            };
            let parts: Vec<String> = if !d.is_empty() {
                match limit {
                    None => v.split(&d).map(str::to_owned).collect(),
                    Some(l) if l > 0 => v.splitn(l as usize, &d).map(str::to_owned).collect(),
                    Some(0) => vec![v.clone()],
                    Some(l) => {
                        let all: Vec<&str> = v.split(&d).collect();
                        let keep = all.len().saturating_sub(l.unsigned_abs() as usize);
                        all[..keep].iter().map(|s| (*s).to_owned()).collect()
                    }
                }
            } else {
                let chars: Vec<char> = v.chars().collect();
                let l = limit.unwrap_or(1);
                if chars.is_empty() {
                    return Ok(Value::list([Value::from(String::new())]));
                }
                if l <= 1 {
                    chars.iter().map(|c| c.to_string()).collect()
                } else if (chars.len() as i64) < l {
                    vec![v.clone()]
                } else {
                    chars
                        .chunks(l as usize)
                        .map(|ch| ch.iter().collect())
                        .collect()
                }
            };
            Ok(Value::list(parts.into_iter().map(Value::from)))
        },
    );
}
