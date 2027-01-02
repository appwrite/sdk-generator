use super::super::util::{s, text};
use crate::runtime::{Natives, Params};

pub(super) fn register(n: &mut Natives) {
    n.filter("lower", Params::new().req("value"), |c, a| {
        Ok(s(text(c, &a[0])?.to_lowercase()))
    });
}
