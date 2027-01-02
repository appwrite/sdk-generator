use super::super::util::{pairs, s, text};
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "join",
        Params::new()
            .req("value")
            .opt("glue", "")
            .opt("and", Value::Null),
        |c, a| {
            let items: Vec<Value> = match pairs(c, &a[0]) {
                Some(p) => p.into_iter().map(|(_, v)| v).collect(),
                None if a[0].is_null() => Vec::new(),
                None => vec![a[0].clone()],
            };
            let glue = text(c, &a[1])?;
            let strs: Result<Vec<String>, _> = items.iter().map(|v| text(c, v)).collect();
            let strs = strs?;
            if strs.is_empty() {
                return Ok(s(String::new()));
            }
            let and = if a[2].is_null() {
                None
            } else {
                Some(text(c, &a[2])?)
            };
            match and {
                Some(and) if and != glue => {
                    if strs.len() == 1 {
                        return Ok(s(strs[0].clone()));
                    }
                    let (last, init) = strs
                        .split_last()
                        .map(|(l, i)| (l.clone(), i.to_vec()))
                        .unwrap_or_default();
                    Ok(s(format!("{}{and}{last}", init.join(&glue))))
                }
                _ => Ok(s(strs.join(&glue))),
            }
        },
    );
}
