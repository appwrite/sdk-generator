//! `DateInterval` as a host value, with `DateInterval::format()`.

use crate::error::Error;
use crate::value::{Object, Value};
use std::any::Any;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
/// A `DateInterval`.
pub struct IntervalValue {
    /// Years.
    pub years: i64,
    /// Months.
    pub months: i64,
    /// Days.
    pub days: i64,
    /// Hours.
    pub hours: i64,
    /// Minutes.
    pub minutes: i64,
    /// Seconds.
    pub seconds: i64,
    /// Microseconds.
    pub micro: i64,
    /// Whether the interval is negative.
    pub invert: bool,
    /// Total days when produced by `DateTime::diff()`.
    pub total_days: Option<i64>,
}

impl IntervalValue {
    /// `new DateInterval($spec)`: `P1Y2M3DT4H5M6S`, `P2W`, `PT36H`.
    pub fn from_spec(spec: &str) -> Result<Self, String> {
        let bad = || format!("DateInterval::__construct(): Unknown or bad format ({spec})");
        let rest = spec.strip_prefix('P').ok_or_else(bad)?;
        if rest.is_empty() {
            return Err(bad());
        }
        let mut out = IntervalValue::default();
        let mut in_time = false;
        let mut number = String::new();
        let mut weeks_or_days = false;
        for ch in rest.chars() {
            match ch {
                '0'..='9' => number.push(ch),
                'T' if !in_time && number.is_empty() => in_time = true,
                unit => {
                    let n: i64 = number.parse().map_err(|_| bad())?;
                    number.clear();
                    match (in_time, unit) {
                        (false, 'Y') => out.years = n,
                        (false, 'M') => out.months = n,
                        (false, 'W') => {
                            let days = n.checked_mul(7).ok_or_else(bad)?;
                            out.days = out.days.checked_add(days).ok_or_else(bad)?;
                            weeks_or_days = true;
                        }
                        (false, 'D') => {
                            out.days = out.days.checked_add(n).ok_or_else(bad)?;
                            weeks_or_days = true;
                        }
                        (true, 'H') => out.hours = n,
                        (true, 'M') => out.minutes = n,
                        (true, 'S') => out.seconds = n,
                        _ => return Err(bad()),
                    }
                }
            }
        }
        let _ = weeks_or_days;
        if !number.is_empty() {
            return Err(bad());
        }
        Ok(out)
    }

    /// `DateInterval::format()`.
    pub fn format(&self, fmt: &str) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            let Some(spec) = chars.next() else {
                out.push('%');
                break;
            };
            match spec {
                'Y' => out.push_str(&format!("{:04}", self.years)),
                'y' => out.push_str(&self.years.to_string()),
                'M' => out.push_str(&format!("{:02}", self.months)),
                'm' => out.push_str(&self.months.to_string()),
                'D' => out.push_str(&format!("{:02}", self.days)),
                'd' => out.push_str(&self.days.to_string()),
                'H' => out.push_str(&format!("{:02}", self.hours)),
                'h' => out.push_str(&self.hours.to_string()),
                'I' => out.push_str(&format!("{:02}", self.minutes)),
                'i' => out.push_str(&self.minutes.to_string()),
                'S' => out.push_str(&format!("{:02}", self.seconds)),
                's' => out.push_str(&self.seconds.to_string()),
                'F' => out.push_str(&format!("{:06}", self.micro)),
                'f' => out.push_str(&self.micro.to_string()),
                'a' => match self.total_days {
                    Some(d) => out.push_str(&d.to_string()),
                    None => out.push_str("(unknown)"),
                },
                'R' => out.push(if self.invert { '-' } else { '+' }),
                'r' => {
                    if self.invert {
                        out.push('-');
                    }
                }
                '%' => out.push('%'),
                other => {
                    out.push('%');
                    out.push(other);
                }
            }
        }
        out
    }
}

impl Object for IntervalValue {
    fn type_name(&self) -> &str {
        "DateInterval"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn property(&self, name: &str) -> Option<Value> {
        Some(match name {
            "y" => Value::Int(self.years),
            "m" => Value::Int(self.months),
            "d" => Value::Int(self.days),
            "h" => Value::Int(self.hours),
            "i" => Value::Int(self.minutes),
            "s" => Value::Int(self.seconds),
            "f" => Value::Float(self.micro as f64 / 1_000_000.0),
            "invert" => Value::Int(i64::from(self.invert)),
            "days" => self.total_days.map_or(Value::Bool(false), Value::Int),
            _ => return None,
        })
    }

    fn has_method(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("format")
    }

    fn call_method(&self, name: &str, args: &[Value]) -> Option<Result<Value, Error>> {
        name.eq_ignore_ascii_case("format").then(|| {
            Ok(Value::from(self.format(
                args.first().and_then(Value::as_str).unwrap_or(""),
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_iso_durations() {
        let i = IntervalValue::from_spec("P1Y2M3DT4H5M6S").expect("spec");
        assert_eq!(
            (i.years, i.months, i.days, i.hours, i.minutes, i.seconds),
            (1, 2, 3, 4, 5, 6)
        );
        assert_eq!(IntervalValue::from_spec("P2W").expect("spec").days, 14);
        assert_eq!(IntervalValue::from_spec("P1W2D").expect("spec").days, 9);
        assert_eq!(IntervalValue::from_spec("PT36H").expect("spec").hours, 36);
        assert_eq!(IntervalValue::from_spec("P2M").expect("spec").months, 2);
        for bad in ["", "P", "2D", "P1", "PT1D", "P1H", "PTT1H", "PXD"] {
            assert_eq!(
                IntervalValue::from_spec(bad).err(),
                Some(format!(
                    "DateInterval::__construct(): Unknown or bad format ({bad})"
                )),
                "{bad}"
            );
        }
    }

    #[test]
    fn rejects_week_scaling_and_day_accumulation_overflow() {
        for spec in ["P9223372036854775807W", "P1317624576693539401W1D"] {
            assert!(IntervalValue::from_spec(spec).is_err(), "{spec}");
        }
    }

    #[test]
    fn format_directives() {
        let i = IntervalValue {
            years: 1,
            months: 2,
            days: 3,
            hours: 4,
            minutes: 5,
            seconds: 6,
            micro: 7000,
            invert: true,
            total_days: Some(400),
        };
        assert_eq!(
            i.format("%Y %y|%M %m|%D %d|%H %h|%I %i|%S %s"),
            "0001 1|02 2|03 3|04 4|05 5|06 6"
        );
        assert_eq!(
            i.format("%F %f %a %R %r %% %x %"),
            "007000 7000 400 - - % %x %"
        );
        let d = IntervalValue::from_spec("P2D").expect("spec");
        assert_eq!(d.format("%a%R%r"), "(unknown)+");
    }

    #[test]
    fn object_interface() {
        let i = IntervalValue::from_spec("P2DT1H").expect("spec");
        assert_eq!(i.property("d"), Some(Value::Int(2)));
        assert_eq!(i.property("days"), Some(Value::Bool(false)));
        assert_eq!(i.property("invert"), Some(Value::Int(0)));
        assert_eq!(i.property("f"), Some(Value::Float(0.0)));
        for p in ["y", "m", "h", "i", "s"] {
            assert!(i.property(p).is_some(), "{p}");
        }
        assert_eq!(i.property("nope"), None);
        assert!(i.has_method("FORMAT") && !i.has_method("x"));
        let out = i
            .call_method("format", &[Value::str("%d/%h")])
            .and_then(Result::ok);
        assert_eq!(out, Some(Value::str("2/1")));
        assert!(i.call_method("x", &[]).is_none());
        assert_eq!(i.type_name(), "DateInterval");
        let days = IntervalValue {
            total_days: Some(5),
            ..i
        };
        assert_eq!(days.property("days"), Some(Value::Int(5)));
    }
}
