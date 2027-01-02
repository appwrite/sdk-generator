use crate::runtime::{Natives, Params};

/// `raw` only matters to the escaper analysis; at runtime it is the identity.
pub(super) fn register(n: &mut Natives) {
    n.filter("raw", Params::new().req("value"), |_, a| Ok(a[0].clone()));
}
