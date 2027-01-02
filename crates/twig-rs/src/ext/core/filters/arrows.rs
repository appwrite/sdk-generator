use super::super::util::{pairs, to_array};
use crate::error::Error;
use crate::runtime::{Call, Natives, Params};
use crate::value::{Array, Key, Value, php};

fn check(
    c: &Call<'_, '_>,
    name: &str,
    a: &Value,
    what: &str,
) -> Result<Vec<(Value, Value)>, Error> {
    pairs(c, a).ok_or_else(|| {
        c.error(format!(
            "The \"{name}\" filter expects a {what}, got \"{}\".",
            a.type_name()
        ))
    })
}

/// `filter`, `map`, `reduce` and `find`: the callbacks are arrow functions.
pub(super) fn register(n: &mut Natives) {
    n.filter("filter", Params::new().req("array").req("arrow"), |c, a| {
        let items = check(c, "filter", &a[0], "sequence/mapping or \"Traversable\"")?;
        let mut out = Array::new();
        for (k, v) in items {
            let r = c.invoke(&a[1], vec![v.clone(), k.clone()])?;
            if php::truthy(&r)
                && let Some(key) = Key::from_value(&k)
            {
                out.insert(key, v);
            }
        }
        Ok(Value::array(out))
    });
    n.filter("map", Params::new().req("array").req("arrow"), |c, a| {
        let items = check(c, "map", &a[0], "sequence or a mapping")?;
        let mut out = Array::new();
        for (k, v) in items {
            let r = c.invoke(&a[1], vec![v, k.clone()])?;
            if let Some(key) = Key::from_value(&k) {
                out.insert(key, r);
            }
        }
        Ok(Value::array(out))
    });
    n.filter(
        "reduce",
        Params::new()
            .req("array")
            .req("arrow")
            .opt("initial", Value::Null),
        |c, a| {
            let items = check(c, "reduce", &a[0], "sequence or a mapping")?;
            let mut acc = a[2].clone();
            for (k, v) in items {
                acc = c.invoke(&a[1], vec![acc, v, k])?;
            }
            Ok(acc)
        },
    );
    n.filter("find", Params::new().req("array").req("arrow"), |c, a| {
        let items = check(c, "find", &a[0], "sequence or a mapping")?;
        for (k, v) in items {
            if php::truthy(&c.invoke(&a[1], vec![v.clone(), k])?) {
                return Ok(v);
            }
        }
        Ok(Value::Null)
    });
    let _ = to_array;
}
