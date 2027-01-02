use super::super::util::{ensure_splittable, merge_traversable, pairs, s, text, to_array};
use crate::runtime::{Natives, Params};
use crate::value::{Array, Key, Value, php};

/// `array_reverse`: string keys are kept, integer keys renumbered unless `preserve_keys`.
pub(super) fn register(n: &mut Natives) {
    n.filter(
        "reverse",
        Params::new().req("value").opt("preserve_keys", false),
        |c, a| {
            let preserve = php::truthy(&a[1]);
            let items = match &a[0] {
                // Renumbering keeps every item of a traversable, even under repeated keys.
                Value::Object(_) if !preserve => match pairs(c, &a[0]) {
                    Some(items) => {
                        let mut merged = Array::new();
                        merge_traversable(c, &mut merged, items, "reverse")?;
                        Some(merged)
                    }
                    None => None,
                },
                other => to_array(c, other),
            };
            if let Some(arr) = items {
                let mut out = Array::new();
                for (k, v) in arr.iter().rev() {
                    match k {
                        Key::Int(_) if !preserve => out.push(v.clone()),
                        _ => out.insert(k.clone(), v.clone()),
                    }
                }
                return Ok(Value::array(out));
            }
            ensure_splittable(c, &a[0], "reverse")?;
            Ok(s(text(c, &a[0])?.chars().rev().collect()))
        },
    );
}
