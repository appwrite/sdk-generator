use super::super::util::to_array;
use crate::error::Error;
use crate::runtime::{Natives, Params};
use crate::value::{Array, Value, php};
use std::cmp::Ordering;

/// `asort` (stable, PHP 8 comparison) or `uasort` with an arrow function.
pub(super) fn register(n: &mut Natives) {
    n.filter(
        "sort",
        Params::new().req("array").opt("arrow", Value::Null),
        |c, a| {
            let Some(arr) = to_array(c, &a[0]) else {
                return Err(c.error(format!(
                    "The \"sort\" filter expects a sequence or a mapping, got \"{}\".",
                    a[0].type_name()
                )));
            };
            let mut items: Vec<(crate::value::Key, Value)> = arr.into_pairs();
            let acc = c.interp.environment_access();
            let mut failure: Option<Error> = None;
            let arrow = a[1].clone();
            items.sort_by(|x, y| {
                if failure.is_some() {
                    return Ordering::Equal;
                }
                let r = if arrow.is_null() {
                    php::compare(&acc, &x.1, &y.1).map_err(Error::from)
                } else {
                    c.invoke(&arrow, vec![x.1.clone(), y.1.clone()])
                        .map(|v| i32::try_from(php::to_int(&v).clamp(-1, 1)).unwrap_or(0))
                };
                match r {
                    Ok(v) => v.cmp(&0),
                    Err(e) => {
                        failure = Some(e);
                        Ordering::Equal
                    }
                }
            });
            if let Some(e) = failure {
                return Err(e);
            }
            Ok(Value::array(items.into_iter().collect::<Array>()))
        },
    );
}
