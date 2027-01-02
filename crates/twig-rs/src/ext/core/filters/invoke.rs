use crate::runtime::{Natives, Params};

pub(super) fn register(n: &mut Natives) {
    n.filter("invoke", Params::new().req("arrow").variadic(), |c, a| {
        let args = a[1]
            .as_array()
            .map(|x| x.values().cloned().collect())
            .unwrap_or_default();
        c.invoke(&a[0], args)
    });
}
