use super::super::util::{s, text};
use crate::runtime::{Natives, Params};

pub(super) fn register(n: &mut Natives) {
    n.filter("nl2br", Params::new().req("value"), |c, a| {
        let t = text(c, &a[0])?;
        let b: Vec<char> = t.chars().collect();
        let mut out = String::with_capacity(t.len());
        let mut i = 0;
        while i < b.len() {
            let ch = b[i];
            if ch == '\r' || ch == '\n' {
                out.push_str("<br />");
                out.push(ch);
                if i + 1 < b.len() && (b[i + 1] == '\r' || b[i + 1] == '\n') && b[i + 1] != ch {
                    out.push(b[i + 1]);
                    i += 1;
                }
            } else {
                out.push(ch);
            }
            i += 1;
        }
        Ok(s(out))
    });
}
