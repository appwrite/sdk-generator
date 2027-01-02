//! `DateTime` and `DateTimeImmutable` as host values.

use super::civil::{Local, MICROS};
use super::format::format_date;
use super::parse::{Parsed, parse};
use super::zone::Zone;
use crate::error::Error;
use crate::value::{Object, Value};
use std::any::Any;

/// An instant with a zone; `immutable` selects the PHP class name.
#[derive(Debug, Clone)]
pub struct DateTimeValue {
    ts: i64,
    micro: i64,
    zone: Zone,
    immutable: bool,
}

fn failure(class: &str, method: &str, input: &str, e: &super::parse::ParseError) -> String {
    // PHP 8.3+ throws `DateMalformedStringException` from the constructor without a prefix.
    let prefix = if method == "__construct" {
        String::new()
    } else {
        format!("{class}::{method}(): ")
    };
    format!(
        "{prefix}Failed to parse time string ({input}) at position {} ({}): {}",
        e.position, e.ch, e.message
    )
}

fn arithmetic_failure(class: &str, method: &str) -> String {
    let prefix = if method == "__construct" {
        String::new()
    } else {
        format!("{class}::{method}(): ")
    };
    format!("{prefix}Date/time arithmetic overflow")
}

fn checked_local_seconds(local: &Local) -> Option<i64> {
    local
        .days()
        .checked_mul(86_400)?
        .checked_add(local.hour.checked_mul(3_600)?)?
        .checked_add(local.minute.checked_mul(60)?)?
        .checked_add(local.second)
}

fn checked_local_to_timestamp(local: &Local, zone: &Zone) -> Option<i64> {
    let naive = checked_local_seconds(local)?;
    naive.checked_sub(zone.info_at(naive).offset)?;
    let timestamp = zone.local_to_timestamp(local);
    timestamp.checked_add(zone.info_at(timestamp).offset)?;
    Some(timestamp)
}

impl DateTimeValue {
    /// A `DateTime` (or `DateTimeImmutable`) at a Unix timestamp plus microseconds.
    pub fn new(ts: i64, micro: i64, zone: Zone, immutable: bool) -> Self {
        let carry = micro.div_euclid(MICROS);
        let ts = match ts.checked_add(carry) {
            Some(ts) => ts,
            None if carry < 0 => i64::MIN,
            None => i64::MAX,
        };
        Self {
            ts,
            micro: micro.rem_euclid(MICROS),
            zone,
            immutable,
        }
    }
    fn try_new(ts: i64, micro: i64, zone: Zone, immutable: bool) -> Option<Self> {
        Some(Self {
            ts: ts.checked_add(micro.div_euclid(MICROS))?,
            micro: micro.rem_euclid(MICROS),
            zone,
            immutable,
        })
    }

    /// The PHP class name.
    pub fn class(&self) -> &'static str {
        if self.immutable {
            "DateTimeImmutable"
        } else {
            "DateTime"
        }
    }

    /// Whether it is a `DateTimeImmutable`.
    pub fn is_immutable(&self) -> bool {
        self.immutable
    }

    /// The Unix timestamp.
    pub fn timestamp(&self) -> i64 {
        self.ts
    }

    /// The microsecond part.
    pub fn micro(&self) -> i64 {
        self.micro
    }

    /// The time zone.
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// The civil (wall-clock) fields in the zone.
    pub fn local(&self) -> Local {
        let offset = self.zone.info_at(self.ts).offset;
        let seconds =
            self.ts
                .checked_add(offset)
                .unwrap_or(if offset < 0 { i64::MIN } else { i64::MAX });
        Local::from_utc_seconds(seconds, self.micro)
    }

    /// Formats like PHP `date()`.
    pub fn format(&self, fmt: &str) -> String {
        format_date(fmt, self.ts, self.micro, &self.zone)
    }

    /// The same instant in another zone.
    pub fn with_zone(&self, zone: Zone) -> Self {
        Self {
            zone,
            ..self.clone()
        }
    }

    /// `new DateTime($input, $zone)` at `now`.
    pub fn from_input(
        input: &str,
        zone: &Zone,
        now: (i64, i64),
        immutable: bool,
    ) -> Result<Self, String> {
        let class = if immutable {
            "DateTimeImmutable"
        } else {
            "DateTime"
        };
        let parsed = parse(input).map_err(|e| failure(class, "__construct", input, &e))?;
        let base = Self::try_new(now.0, now.1, zone.clone(), immutable)
            .ok_or_else(|| arithmetic_failure(class, "__construct"))?;
        base.resolve(&parsed, true, "__construct")
    }

    /// `$date->modify($modifier)` on a copy.
    pub fn modified(&self, modifier: &str) -> Result<Self, String> {
        let parsed = parse(modifier).map_err(|e| failure(self.class(), "modify", modifier, &e))?;
        if parsed.timestamp.is_some() {
            return Err(format!(
                "{}::modify(): Failed to parse time string ({modifier}) at position 0 (@): Unexpected character",
                self.class()
            ));
        }
        self.resolve(&parsed, false, "modify")
    }

    /// Applies a parsed string to `self` as the base time (timelib's `fill_holes` + update).
    fn resolve(&self, p: &Parsed, constructor: bool, method: &str) -> Result<Self, String> {
        let mut zone = self.zone.clone();
        let (mut ts, mut micro) = (self.ts, self.micro);
        if let Some((secs, us)) = p.timestamp {
            (ts, micro) = (secs, us);
        }
        if constructor && let Some(z) = &p.zone {
            zone = z.clone();
        }
        let base_seconds = ts
            .checked_add(zone.info_at(ts).offset)
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        let base = Local::from_utc_seconds(base_seconds, micro);
        let (mut h, mut mi, mut s, mut us) = (base.hour, base.minute, base.second, base.micro);
        match p.time {
            Some((ph, pmi, ps, pus)) => (h, mi, s, us) = (ph, pmi, ps, pus),
            None if constructor && p.has_date() => (h, mi, s, us) = (0, 0, 0, 0),
            None => {}
        }
        let local = Local::new(
            p.year.unwrap_or(base.year),
            p.month.unwrap_or(base.month),
            p.day.unwrap_or(base.day),
            h,
            mi,
            s,
            us,
        );
        let local = p
            .rel
            .apply_calendar(local)
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        let ts = checked_local_to_timestamp(&local, &zone)
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        let micro = local
            .micro
            .checked_add(p.rel.micro)
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        let secs = p
            .rel
            .hour
            .checked_mul(3_600)
            .and_then(|hours| {
                p.rel
                    .minute
                    .checked_mul(60)
                    .and_then(|minutes| hours.checked_add(minutes))
            })
            .and_then(|secs| secs.checked_add(p.rel.second))
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        let ts = ts
            .checked_add(secs)
            .ok_or_else(|| arithmetic_failure(self.class(), method))?;
        Self::try_new(ts, micro, zone, self.immutable)
            .ok_or_else(|| arithmetic_failure(self.class(), method))
    }
}

fn arg_str(args: &[Value], i: usize) -> Option<String> {
    args.get(i).and_then(|v| v.as_str()).map(str::to_owned)
}

impl Object for DateTimeValue {
    fn type_name(&self) -> &str {
        self.class()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn parent_types(&self) -> Vec<String> {
        vec!["DateTimeInterface".to_owned()]
    }

    /// `((array) $object)['date' | 'timezone' | 'timezone_type']`.
    fn property(&self, name: &str) -> Option<Value> {
        Some(match name {
            "date" => Value::from(self.format("Y-m-d H:i:s.u")),
            "timezone_type" => Value::Int(self.zone.kind_id()),
            "timezone" => Value::from(self.zone.name()),
            _ => return None,
        })
    }

    fn has_method(&self, name: &str) -> bool {
        matches!(
            name.to_ascii_lowercase().as_str(),
            "format"
                | "gettimestamp"
                | "gettimezone"
                | "getoffset"
                | "modify"
                | "settimezone"
                | "diff"
        )
    }

    fn call_method(&self, name: &str, args: &[Value]) -> Option<Result<Value, Error>> {
        let name = name.to_ascii_lowercase();
        let bad = |m: String| {
            Some(Err(Error::runtime(format!(
                "An exception has been thrown during the rendering of a template (\"{m}\")."
            ))))
        };
        Some(Ok(match name.as_str() {
            "format" => Value::from(self.format(&arg_str(args, 0).unwrap_or_default())),
            "gettimestamp" => Value::Int(self.ts),
            "getoffset" => Value::Int(self.zone.info_at(self.ts).offset),
            "gettimezone" => Value::Object(std::sync::Arc::new(super::zone_value::ZoneValue::new(self.zone.clone()))),
            "settimezone" => match args.first() {
                Some(Value::Object(o)) => match o.as_any().downcast_ref::<super::zone_value::ZoneValue>() {
                    Some(z) => Value::Object(std::sync::Arc::new(self.with_zone(z.zone().clone()))),
                    None => return bad(format!("DateTime::setTimezone(): Argument #1 ($timezone) must be of type DateTimeZone, {} given", args.first().map_or_else(|| "null".to_owned(), Value::type_name))),
                },
                _ => return bad(format!("DateTime::setTimezone(): Argument #1 ($timezone) must be of type DateTimeZone, {} given", args.first().map_or_else(|| "null".to_owned(), Value::type_name))),
            },
            "diff" => match args.first() {
                Some(Value::Object(o)) => match o.as_any().downcast_ref::<DateTimeValue>() {
                    Some(other) => Value::Object(std::sync::Arc::new(super::diff::diff(
                        self,
                        other,
                        args.get(1).is_some_and(crate::value::php::truthy),
                    ))),
                    None => return bad("DateTime::diff(): Argument #1 ($targetObject) must be of type DateTimeInterface".to_owned()),
                },
                _ => return bad(format!("DateTime::diff(): Argument #1 ($targetObject) must be of type DateTimeInterface, {} given", args.first().map_or_else(|| "null".to_owned(), Value::type_name))),
            },
            "modify" => match self.modified(&arg_str(args, 0).unwrap_or_default()) {
                Ok(v) => Value::Object(std::sync::Arc::new(v)),
                Err(m) => return bad(m),
            },
            _ => return None,
        }))
    }

    fn compare_to(&self, other: &dyn Object) -> Option<i32> {
        let o = other.as_any().downcast_ref::<DateTimeValue>()?;
        Some(match (self.ts, self.micro).cmp(&(o.ts, o.micro)) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: (i64, i64) = (1_286_199_900, 250_000); // 2010-10-04 13:45:00.25 UTC

    fn utc(input: &str) -> DateTimeValue {
        DateTimeValue::from_input(input, &Zone::utc(), NOW, false).expect(input)
    }

    fn show(d: &DateTimeValue) -> String {
        d.format("Y-m-d H:i:s.u e")
    }

    #[test]
    fn constructor_fills_holes_from_now() {
        assert_eq!(show(&utc("now")), "2010-10-04 13:45:00.250000 UTC");
        assert_eq!(show(&utc("")), "2010-10-04 13:45:00.250000 UTC");
        assert_eq!(show(&utc("2011-02-03")), "2011-02-03 00:00:00.000000 UTC");
        assert_eq!(
            show(&utc("2011-02-03 04:05")),
            "2011-02-03 04:05:00.000000 UTC"
        );
        assert_eq!(show(&utc("16:30")), "2010-10-04 16:30:00.000000 UTC");
        assert_eq!(show(&utc("today")), "2010-10-04 00:00:00.000000 UTC");
        assert_eq!(
            show(&utc("tomorrow noon")),
            "2010-10-05 12:00:00.000000 UTC"
        );
        assert_eq!(show(&utc("@86400")), "1970-01-02 00:00:00.000000 +00:00");
    }

    #[test]
    fn zones_come_from_the_string_or_the_argument() {
        let paris = Zone::parse("Europe/Paris").expect("zone");
        let d = DateTimeValue::from_input("2010-10-04 13:45", &paris, NOW, true).expect("parse");
        assert_eq!(d.timestamp(), 1_286_199_900 - 7200);
        assert_eq!(d.class(), "DateTimeImmutable");
        let d = DateTimeValue::from_input("2010-10-04 13:45 +04:00", &paris, NOW, false)
            .expect("parse");
        assert_eq!(d.timestamp(), 1_286_199_900 - 4 * 3600);
        assert_eq!(d.zone().name(), "+04:00");
    }

    #[test]
    fn relative_modifiers() {
        let base = utc("2010-10-04 13:45:00");
        let m = |s: &str| show(&base.modified(s).expect(s));
        assert_eq!(m("-1day"), "2010-10-03 13:45:00.000000 UTC");
        assert_eq!(m("+1 month"), "2010-11-04 13:45:00.000000 UTC");
        assert_eq!(m("+90 minutes"), "2010-10-04 15:15:00.000000 UTC");
        assert_eq!(m("next friday"), "2010-10-08 00:00:00.000000 UTC");
        assert_eq!(
            m("last day of this month"),
            "2010-10-31 13:45:00.000000 UTC"
        );
        assert_eq!(
            m("first day of next month midnight"),
            "2010-11-01 00:00:00.000000 UTC"
        );
        assert_eq!(m("2011-01-01"), "2011-01-01 13:45:00.000000 UTC");
        assert_eq!(m("+500 usec"), "2010-10-04 13:45:00.000500 UTC");
        assert_eq!(m("noon"), "2010-10-04 12:00:00.000000 UTC");
    }

    #[test]
    fn hour_arithmetic_uses_elapsed_time_across_dst() {
        let paris = Zone::parse("Europe/Paris").expect("zone");
        let d = DateTimeValue::from_input("2010-03-28 01:30", &paris, NOW, false).expect("parse");
        assert_eq!(
            d.modified("+1 hour").expect("modify").format("H:i"),
            "03:30"
        );
        assert_eq!(d.modified("+1 day").expect("modify").format("H:i"), "01:30");
    }

    #[test]
    fn failures_use_php_messages() {
        assert_eq!(
            DateTimeValue::from_input("foo", &Zone::utc(), NOW, false)
                .err()
                .as_deref(),
            Some(
                "Failed to parse time string (foo) at position 0 (f): The timezone could not be found in the database"
            )
        );
        let d = utc("now");
        assert_eq!(
            d.modified("#").err().as_deref(),
            Some(
                "DateTime::modify(): Failed to parse time string (#) at position 0 (#): Unexpected character"
            )
        );
        assert!(d.modified("@5").is_err());
    }

    #[test]
    fn arithmetic_overflow_is_a_clean_error() {
        let offset_error =
            DateTimeValue::from_input("now", &Zone::from_offset(1), (i64::MAX, 0), false)
                .expect_err("zone offset overflows");
        assert!(offset_error.contains("arithmetic overflow"));

        let base = utc("2010-10-04 13:45:00.25");
        assert!(
            base.modified("+9223372036854775807 microseconds")
                .expect_err("microsecond addition overflows")
                .contains("arithmetic overflow")
        );
        assert!(
            base.modified("+9223372036854775807 weeks")
                .expect_err("relative week scaling overflows")
                .contains("arithmetic overflow")
        );
    }

    impl DateTimeValue {
        fn into_object(self) -> Box<dyn Object> {
            Box::new(self)
        }
    }

    #[test]
    fn object_interface() {
        let d = utc("2010-10-04 13:45:00");
        let call =
            |name: &str, args: &[Value]| d.call_method(name, args).expect("method").expect("ok");
        assert_eq!(call("format", &[Value::str("Y")]), Value::str("2010"));
        assert_eq!(call("getTimestamp", &[]), Value::Int(1_286_199_900));
        assert_eq!(call("getOffset", &[]), Value::Int(0));
        assert!(d.has_method("FORMAT") && d.has_method("diff") && !d.has_method("nope"));
        assert!(d.call_method("nope", &[]).is_none());
        let me = Value::Object(std::sync::Arc::new(d.clone()));
        assert!(matches!(
            d.call_method("diff", &[me, Value::Bool(true)]),
            Some(Ok(Value::Object(_)))
        ));
        assert!(matches!(
            d.call_method("diff", &[Value::Int(1)]),
            Some(Err(_))
        ));
        let modified = call("modify", &[Value::str("+1 day")]);
        let Value::Object(o) = &modified else {
            panic!("object")
        };
        assert_eq!(d.compare_to(&**o), Some(-1));
        assert_eq!(o.compare_to(&*d.clone().into_object()), Some(1));
        assert_eq!(d.compare_to(&*d.clone().into_object()), Some(0));
        assert!(
            d.call_method("modify", &[Value::str("#")])
                .expect("some")
                .is_err()
        );
        let tz = call("getTimezone", &[]);
        let moved = call("setTimezone", &[tz]);
        assert!(matches!(moved, Value::Object(_)));
        assert!(
            d.call_method("setTimezone", &[Value::Null])
                .expect("some")
                .is_err()
        );
        assert_eq!(
            d.property("date"),
            Some(Value::str("2010-10-04 13:45:00.000000"))
        );
        assert_eq!(d.property("timezone_type"), Some(Value::Int(3)));
        assert_eq!(d.property("timezone"), Some(Value::str("UTC")));
        assert_eq!(d.property("other"), None);
        assert_eq!(d.type_name(), "DateTime");
        assert_eq!(d.parent_types(), ["DateTimeInterface"]);
        assert!(!d.is_immutable());
        assert_eq!((d.micro(), d.local().hour), (0, 13));
    }
}
