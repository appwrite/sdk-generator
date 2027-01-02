use super::slice::slice_value;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "last",
        Params::new().req("value"),
        |c, a| match slice_value(c, &a[0], -1, Some(1), false)? {
            Value::Array(arr) => Ok(arr.first().map_or(Value::Bool(false), |(_, v)| v.clone())),
            other => Ok(other),
        },
    );
}
