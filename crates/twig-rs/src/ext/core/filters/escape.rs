use crate::escaper;
use crate::runtime::{Builtin, Natives, Params};
use crate::value::Value;

pub(super) fn register(n: &mut Natives) {
    let params = || {
        Params::new()
            .req("value")
            .opt("strategy", "html")
            .opt("charset", Value::Null)
            .opt("auto_escape", false)
    };
    for name in ["escape", "e"] {
        n.filter(name, params(), |c, a| {
            escaper::escape_value(c, &a[0], &a[1], &a[2], &a[3])
        });
    }
    n.tag_filter("escape", Builtin::Escape);
    n.tag_filter("e", Builtin::Escape);
}
