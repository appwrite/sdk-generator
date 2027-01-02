use super::super::util::to_array;
use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.test("sequence", Params::new().req("value"), |c, a| {
        Ok(Value::Bool(to_array(c, &a[0]).is_some_and(|x| x.is_list())))
    });
}
