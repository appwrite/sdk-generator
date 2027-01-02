use super::super::util::to_array;
use crate::runtime::{Natives, Params};
use crate::value::{Array, Key, Value, php};

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "batch",
        Params::new().req("items").req("size").opt("fill", Value::Null).opt("preserve_keys", true),
        |c, a| {
            let Some(arr) = to_array(c, &a[0]) else {
                return Err(c.error(format!(
                    "The \"batch\" filter expects a sequence or a mapping, got \"{}\".",
                    a[0].type_name()
                )));
            };
            let size = php::to_float(&a[1]).ceil() as i64;
            if size < 1 {
                return Err(c.error("An exception has been thrown during the rendering of a template (\"array_chunk(): Argument #2 ($length) must be greater than 0\")."));
            }
            let preserve = php::truthy(&a[3]);
            let mut chunks: Vec<Array> = Vec::new();
            for (i, (k, v)) in arr.iter().enumerate() {
                if i as i64 % size == 0 {
                    chunks.push(Array::new());
                }
                if let Some(last) = chunks.last_mut() {
                    match (preserve, k) {
                        (true, _) => last.insert(k.clone(), v.clone()),
                        _ => last.push(v.clone()),
                    }
                }
            }
            if !a[2].is_null()
                && let Some(last) = chunks.last_mut()
            {
                let missing = size - last.len() as i64;
                for _ in 0..missing.max(0) {
                    last.push(a[2].clone());
                }
            }
            let _ = Key::Int(0);
            Ok(Value::list(chunks.into_iter().map(Value::array)))
        },
    );
}
