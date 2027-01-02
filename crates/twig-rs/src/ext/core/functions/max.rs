use crate::runtime::{Natives, Params};
use crate::value::{Value, php};

/// `max()` over one iterable or several arguments (first maximum wins).
pub(super) fn register(n: &mut Natives) {
    n.function("max", Params::new().req("value").variadic(), |c, a| {
        let items = super::min::items(c, &a[0], &a[1], "max")?;
        let acc = c.interp.environment_access();
        let mut best: Option<Value> = None;
        for v in items {
            best = Some(match best {
                None => v,
                Some(b) => {
                    if php::compare(&acc, &v, &b).map_err(crate::error::Error::from)? > 0 {
                        v
                    } else {
                        b
                    }
                }
            });
        }
        Ok(best.unwrap_or(Value::Null))
    });
}
