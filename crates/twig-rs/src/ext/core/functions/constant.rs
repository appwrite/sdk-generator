use crate::runtime::{Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    n.function(
        "constant",
        Params::new()
            .req("constant")
            .opt("object", Value::Null)
            .opt("check_defined", false),
        |c, a| {
            let object = if a[1].is_null() { None } else { Some(&a[1]) };
            let check = crate::value::php::truthy(&a[2]);
            match c.interp.lookup_constant_value(&a[0], object) {
                Some(v) => Ok(if check { Value::Bool(true) } else { v }),
                None if check => Ok(Value::Bool(false)),
                None => {
                    let name = super::super::util::text(c, &a[0])?;
                    Err(c.error(format!("Constant \"{name}\" is undefined.")))
                }
            }
        },
    );
}
