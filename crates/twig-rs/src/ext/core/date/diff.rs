//! `DateTime::diff()` (timelib's `timelib_diff` with `timelib_do_rel_normalize`).

use super::civil::{Local, days_in_month};
use super::datetime::DateTimeValue;
use super::interval::IntervalValue;

/// Wall-clock reading of `d`: its own zone's when both dates share one, UTC otherwise.
fn local_of(d: &DateTimeValue, same_zone: bool) -> Local {
    let offset = if same_zone {
        d.zone().info_at(d.timestamp()).offset
    } else {
        0
    };
    Local::from_utc_seconds(d.timestamp() + offset, d.micro())
}

pub(super) fn diff(a: &DateTimeValue, b: &DateTimeValue, absolute: bool) -> IntervalValue {
    let same_zone = a.zone().name() == b.zone().name();
    let invert = (a.timestamp(), a.micro()) > (b.timestamp(), b.micro());
    let (early, late) = if invert { (b, a) } else { (a, b) };
    let (e, l) = (local_of(early, same_zone), local_of(late, same_zone));
    let (mut y, mut m, mut d) = (l.year - e.year, l.month - e.month, l.day - e.day);
    let (mut h, mut i, mut s, mut us) = (
        l.hour - e.hour,
        l.minute - e.minute,
        l.second - e.second,
        l.micro - e.micro,
    );
    if us < 0 {
        us += 1_000_000;
        s -= 1;
    }
    if s < 0 {
        s += 60;
        i -= 1;
    }
    if i < 0 {
        i += 60;
        h -= 1;
    }
    if h < 0 {
        h += 24;
        d -= 1;
    }
    // Borrow days from months: backwards from the later date's month, or forwards from the
    // earlier one's when the result is inverted.
    let (mut year, mut month) = if invert {
        (e.year, e.month)
    } else {
        (l.year, l.month)
    };
    while d < 0 {
        if invert {
            d += days_in_month(year, month);
            m -= 1;
            month += 1;
            if month > 12 {
                month = 1;
                year += 1;
            }
        } else {
            m -= 1;
            month -= 1;
            if month < 1 {
                month = 12;
                year -= 1;
            }
            d += days_in_month(year, month);
        }
    }
    if m < 0 {
        m += 12;
        y -= 1;
    }
    let total =
        (l.as_utc_seconds() - e.as_utc_seconds() - i64::from(l.micro < e.micro)).div_euclid(86_400);
    IntervalValue {
        years: y,
        months: m,
        days: d,
        hours: h,
        minutes: i,
        seconds: s,
        micro: us,
        invert: invert && !absolute,
        total_days: Some(total),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::core::date::zone::Zone;

    fn at(s: &str) -> DateTimeValue {
        DateTimeValue::from_input(s, &Zone::utc(), (0, 0), false).expect(s)
    }

    fn show(a: &str, b: &str) -> String {
        let i = diff(&at(a), &at(b), false);
        format!(
            "{}{} {}y {}m {}d {}:{}:{} days={:?}",
            if i.invert { "-" } else { "+" },
            i.total_days.unwrap_or(-1),
            i.years,
            i.months,
            i.days,
            i.hours,
            i.minutes,
            i.seconds,
            i.total_days
        )
    }

    #[test]
    fn borrows_days_like_timelib() {
        assert_eq!(
            show("2024-01-01", "2024-03-01"),
            "+60 0y 2m 0d 0:0:0 days=Some(60)"
        );
        assert_eq!(
            show("2024-03-01", "2024-01-01"),
            "-60 0y 2m 0d 0:0:0 days=Some(60)"
        );
        assert_eq!(
            show("2024-01-31", "2025-03-01"),
            "+395 1y 0m 29d 0:0:0 days=Some(395)"
        );
        assert_eq!(
            show("2024-01-01 10:00", "2024-01-01 09:30"),
            "-0 0y 0m 0d 0:30:0 days=Some(0)"
        );
        assert!(!diff(&at("2024-03-01"), &at("2024-01-01"), true).invert);
        // Inverted results borrow forwards from the earlier month.
        assert_eq!(
            show("2025-03-01", "2024-01-31"),
            "-395 1y 1m 1d 0:0:0 days=Some(395)"
        );
        assert_eq!(
            show("2024-01-01 00:00:01.5", "2024-01-01 00:00:03"),
            "+0 0y 0m 0d 0:0:1 days=Some(0)"
        );
        // Different zones compare in UTC.
        let paris = Zone::parse("Europe/Paris").expect("zone");
        let a = DateTimeValue::from_input("2024-01-01 12:00", &paris, (0, 0), false).expect("a");
        let i = diff(&a, &at("2024-01-01 12:00"), false);
        assert_eq!((i.hours, i.invert), (1, false));
    }
}
