use super::super::util::{s, text};
use crate::runtime::{Natives, Params};

pub(super) fn register(n: &mut Natives) {
    n.filter("spaceless", Params::new().req("value"), |c, a| {
        let t = text(c, &a[0])?;
        let b: Vec<char> = t.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < b.len() {
            if b[i] == '>' {
                let mut j = i + 1;
                while j < b.len() && b[j].is_whitespace() {
                    j += 1;
                }
                if j > i + 1 && j < b.len() && b[j] == '<' {
                    out.push('>');
                    i = j;
                    continue;
                }
            }
            out.push(b[i]);
            i += 1;
        }
        Ok(s(out.trim().to_owned()))
    });
}
