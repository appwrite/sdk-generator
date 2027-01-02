use super::super::util::{s, text};
use crate::runtime::{Natives, Params};

pub(super) fn register(n: &mut Natives) {
    n.filter("capitalize", Params::new().req("value"), |c, a| {
        let t = text(c, &a[0])?;
        let mut chars = t.chars();
        let first: String = chars
            .next()
            .map(|f| f.to_uppercase().collect())
            .unwrap_or_default();
        Ok(s(first + &chars.as_str().to_lowercase()))
    });
}
