use super::super::util::text;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.filter("length", Params::new().req("value"), |c, a| {
        Ok(Value::from(match &a[0] {
            Value::Null => 0,
            Value::Array(arr) => arr.len(),
            Value::Object(o) => {
                let acc = c.interp.environment_access();
                match acc
                    .count(&**o)
                    .or_else(|| acc.iterate(&**o).map(|p| p.len()))
                {
                    Some(n) => n,
                    None => text(c, &a[0]).map_or(1, |s| s.chars().count()),
                }
            }
            v => text(c, v)?.chars().count(),
        }))
    });
}
