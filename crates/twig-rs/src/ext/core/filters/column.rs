use super::super::util::{pairs, text};
use crate::error::{Error, ErrorKind};
use crate::runtime::{Call, Natives, Params};
use crate::value::{Array, Key, Value};

fn field(c: &Call<'_, '_>, row: &Value, name: &Value) -> Result<Option<Value>, Error> {
    match row {
        Value::Array(a) => Ok(Key::from_value(name).and_then(|k| a.get(&k).cloned())),
        Value::Object(o) => {
            let n = match text(c, name) {
                Ok(n) => n,
                Err(e) if e.kind() == ErrorKind::Security => return Err(e),
                Err(_) => return Ok(None),
            };
            match c.interp.environment_access().property(&**o, &n) {
                Ok(value) => Ok(value),
                Err(e) if e.kind() == ErrorKind::Security => Err(e),
                Err(_) => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

pub(super) fn register(n: &mut Natives) {
    n.filter(
        "column",
        Params::new()
            .req("array")
            .req("name")
            .opt("index", Value::Null),
        |c, a| {
            let Some(rows) = pairs(c, &a[0]) else {
                return Err(c.error(format!(
                    "The \"column\" filter expects a sequence or a mapping, got \"{}\".",
                    a[0].type_name()
                )));
            };
            let mut out = Array::new();
            for (_, row) in rows {
                let selected = if a[1].is_null() {
                    Some(row.clone())
                } else {
                    field(c, &row, &a[1])?
                };
                let Some(v) = selected else {
                    continue;
                };
                let key = if a[2].is_null() {
                    None
                } else {
                    field(c, &row, &a[2])?.and_then(|k| Key::from_value(&k))
                };
                match key {
                    Some(k) => out.insert(k, v),
                    None => out.push(v),
                }
            }
            Ok(Value::array(out))
        },
    );
}
