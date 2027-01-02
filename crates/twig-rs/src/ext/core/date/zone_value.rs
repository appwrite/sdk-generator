//! `DateTimeZone` as a host value.

use super::datetime::DateTimeValue;
use super::zone::Zone;
use crate::value::{Object, Value};
use std::any::Any;

#[derive(Debug, Clone)]
/// A `DateTimeZone`.
pub struct ZoneValue {
    zone: Zone,
}

impl ZoneValue {
    /// Wraps `zone`.
    pub fn new(zone: Zone) -> Self {
        Self { zone }
    }

    /// The wrapped zone.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }
}

impl Object for ZoneValue {
    fn type_name(&self) -> &str {
        "DateTimeZone"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn has_method(&self, name: &str) -> bool {
        matches!(name.to_ascii_lowercase().as_str(), "getname" | "getoffset")
    }

    fn call_method(
        &self,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, crate::error::Error>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.zone.name()),
            "getoffset" => {
                let ts = match args.first() {
                    Some(Value::Object(o)) => {
                        o.as_any().downcast_ref::<DateTimeValue>()?.timestamp()
                    }
                    _ => return None,
                };
                Value::Int(self.zone.info_at(ts).offset)
            }
            _ => return None,
        }))
    }

    fn compare_to(&self, other: &dyn Object) -> Option<i32> {
        let o = other.as_any().downcast_ref::<ZoneValue>()?;
        (o.zone == self.zone).then_some(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn name_offset_and_equality() {
        let paris = ZoneValue::new(Zone::parse("Europe/Paris").expect("zone"));
        let now = Value::Object(Arc::new(DateTimeValue::new(
            1_286_199_900,
            0,
            Zone::utc(),
            false,
        )));
        let call = |z: &ZoneValue, m: &str, a: &[Value]| z.call_method(m, a).and_then(Result::ok);
        assert_eq!(
            call(&paris, "getName", &[]),
            Some(Value::str("Europe/Paris"))
        );
        assert_eq!(call(&paris, "getOffset", &[now]), Some(Value::Int(7200)));
        assert_eq!(call(&paris, "getOffset", &[Value::Null]), None);
        assert_eq!(call(&paris, "nope", &[]), None);
        assert!(paris.has_method("GETNAME") && !paris.has_method("x"));
        assert_eq!(paris.type_name(), "DateTimeZone");
        let other = ZoneValue::new(Zone::utc());
        assert_eq!(paris.compare_to(&paris.clone()), Some(0));
        assert_eq!(paris.compare_to(&other), None);
        assert_eq!(
            paris.compare_to(&DateTimeValue::new(0, 0, Zone::utc(), false)),
            None
        );
    }
}
