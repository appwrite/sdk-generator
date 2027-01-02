use super::super::util::to_array;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.test("mapping", Params::new().req("value"), |c, a| {
        let is_map = match to_array(c, &a[0]) {
            Some(x) => !x.is_list(),
            None => matches!(a[0], Value::Object(_)),
        };
        Ok(Value::Bool(is_map))
    });
}
