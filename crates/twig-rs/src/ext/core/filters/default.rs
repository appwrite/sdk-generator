use crate::runtime::{Natives, Params};
use crate::value::Value;

/// `default`: the fallback when the value is empty (`empty` test semantics).
pub(super) fn register(n: &mut Natives) {
    n.filter(
        "default",
        Params::new().req("value").opt("default", ""),
        |c, a| {
            if super::super::tests::is_empty(c, &a[0])? {
                Ok(a[1].clone())
            } else {
                Ok(a[0].clone())
            }
        },
    );
    let _ = Value::Null;
}
