use crate::error::{Error, ErrorKind};
use crate::runtime::{Call, Natives, Params};
use crate::value::Value;

pub(crate) fn is_empty(c: &Call<'_, '_>, v: &Value) -> Result<bool, Error> {
    match v {
        Value::Null => Ok(true),
        Value::Bool(b) => Ok(!b),
        Value::Str(s) => Ok(s.is_empty()),
        Value::Array(a) => Ok(a.is_empty()),
        Value::Markup(m) => Ok(m.is_empty()),
        Value::Object(o) => {
            let acc = c.interp.environment_access();
            if let Some(n) = acc.count(&**o) {
                return Ok(n == 0);
            }
            // Stops at the first item so a generator can still be iterated.
            if let Some(mut items) = acc.iterate_lazy(&**o) {
                return Ok(items.next().is_none());
            }
            match acc.try_object_to_string(&**o) {
                Ok(Some(s)) => Ok(s.is_empty()),
                Ok(None) => Ok(false),
                Err(e) if e.kind() == ErrorKind::Security => Err(e),
                Err(_) => Ok(false),
            }
        }
        _ => Ok(false),
    }
}

pub(super) fn register(n: &mut Natives) {
    n.test("empty", Params::new().req("value"), |c, a| {
        Ok(Value::Bool(is_empty(c, &a[0])?))
    });
}
