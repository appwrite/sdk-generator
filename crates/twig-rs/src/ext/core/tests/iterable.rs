use super::super::util::is_iterable;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.test("iterable", Params::new().req("value"), |c, a| {
        Ok(Value::Bool(is_iterable(c, &a[0])))
    });
}
