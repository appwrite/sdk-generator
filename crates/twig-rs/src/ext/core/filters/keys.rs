use super::super::util::pairs;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.filter("keys", Params::new().req("value"), |c, a| {
        Ok(Value::list(
            pairs(c, &a[0])
                .unwrap_or_default()
                .into_iter()
                .map(|(k, _)| k),
        ))
    });
}
