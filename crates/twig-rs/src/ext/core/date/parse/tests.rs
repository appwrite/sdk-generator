//! Tests of the `strtotime()` subset.

use super::*;

fn ok(src: &str) -> Parsed {
    parse(src).unwrap_or_else(|e| panic!("{src}: {e:?}"))
}

fn err(src: &str) -> (usize, char, &'static str) {
    let e = parse(src).expect_err(src);
    (e.position, e.ch, e.message)
}

#[test]
fn empty_and_now_change_nothing() {
    for src in ["", "now", "  "] {
        let p = ok(src);
        assert!(
            !p.has_date() && p.time.is_none() && p.rel.is_empty(),
            "{src}"
        );
    }
}

#[test]
fn iso_dates_and_times() {
    let p = ok("2010-10-04 13:45");
    assert_eq!(
        (p.year, p.month, p.day, p.time),
        (Some(2010), Some(10), Some(4), Some((13, 45, 0, 0)))
    );
    let p = ok("2010-01-28T15:00:00+04:00");
    assert_eq!(p.time, Some((15, 0, 0, 0)));
    assert_eq!(
        p.zone.map(|z| z.name().to_owned()).as_deref(),
        Some("+04:00")
    );
    let p = ok("2010/1/2 01:02:03.5");
    assert_eq!(
        (p.month, p.day, p.time),
        (Some(1), Some(2), Some((1, 2, 3, 500_000)))
    );
    let p = ok("2010-10");
    assert_eq!((p.month, p.day), (Some(10), Some(1)));
    let p = ok("20101004");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
}

#[test]
fn other_date_styles() {
    let p = ok("10/04/2010");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    let p = ok("4/5/70");
    assert_eq!((p.year, p.month, p.day), (Some(1970), Some(4), Some(5)));
    let p = ok("04-10-2010");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    let p = ok("04.10.10");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    let p = ok("4th October 2010");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    let p = ok("October 4, 2010");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    let p = ok("Oct 2010");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(1)));
    let p = ok("oct");
    assert_eq!((p.year, p.month, p.day), (None, Some(10), None));
    let p = ok("5 oct. 2010 5pm");
    assert_eq!((p.day, p.time), (Some(5), Some((17, 0, 0, 0))));
}

#[test]
fn times_and_meridians() {
    assert_eq!(ok("5pm").time, Some((17, 0, 0, 0)));
    assert_eq!(ok("12 am").time, Some((0, 0, 0, 0)));
    assert_eq!(ok("12:30 PM").time, Some((12, 30, 0, 0)));
    assert_eq!(ok("noon").time, Some((12, 0, 0, 0)));
    assert_eq!(ok("midnight").time, Some((0, 0, 0, 0)));
    assert_eq!(ok("24:00").time, Some((24, 0, 0, 0)));
}

#[test]
fn timestamps_and_zones() {
    let p = ok("@1286199900");
    assert_eq!(p.timestamp, Some((1_286_199_900, 0)));
    assert_eq!(
        p.zone.map(|z| z.name().to_owned()).as_deref(),
        Some("+00:00")
    );
    assert_eq!(ok("@-5.25").timestamp, Some((-5, -250_000)));
    assert_eq!(ok("@1.1234567").timestamp, Some((1, 123_456)));
    for (src, want) in [
        ("13:00 UTC", "UTC"),
        ("13:00 Z", "Z"),
        ("13:00 Europe/Paris", "Europe/Paris"),
        ("13:00 EST", "EST"),
        ("13:00 +0200", "+02:00"),
        ("13:00 -05:30", "-05:30"),
    ] {
        assert_eq!(
            ok(src).zone.map(|z| z.name().to_owned()).as_deref(),
            Some(want),
            "{src}"
        );
    }
}

#[test]
fn relative_expressions() {
    let r = |src: &str| ok(src).rel;
    assert_eq!(r("+1 day").day, 1);
    assert_eq!(r("-1day").day, -1);
    assert_eq!(r("+2 weeks").day, 14);
    assert_eq!(r("3 months ago").month, -3);
    assert_eq!(r("--1 hour").hour, 1);
    assert_eq!(r("next month").month, 1);
    assert_eq!(r("last year").year, -1);
    assert_eq!(r("previous day").day, -1);
    assert_eq!(r("this week").day, 0);
    assert_eq!(r("+1 day 2 hours").hour, 2);
    assert_eq!(ok("tomorrow").rel.day, 1);
    assert_eq!(ok("yesterday").rel.day, -1);
    assert_eq!(ok("tomorrow").time, Some((0, 0, 0, 0)));
}

#[test]
fn weekdays_and_day_of() {
    let p = ok("monday");
    assert_eq!(
        p.rel.weekday,
        Some(WeekdayRel {
            weekday: 1,
            behavior: 1
        })
    );
    assert_eq!(p.time, Some((0, 0, 0, 0)));
    let p = ok("next friday");
    assert_eq!(
        p.rel.weekday,
        Some(WeekdayRel {
            weekday: 5,
            behavior: 0
        })
    );
    assert_eq!(p.rel.day, 0);
    let p = ok("last monday");
    assert_eq!((p.rel.weekday.map(|w| w.weekday), p.rel.day), (Some(1), -7));
    assert_eq!(ok("first day of next month").rel.day_of, Some(DayOf::First));
    assert_eq!(
        ok("last day of february 2011").rel.day_of,
        Some(DayOf::Last)
    );
    assert_eq!(ok("last day").rel.day, -1);
}

#[test]
fn errors_follow_timelib() {
    assert_eq!(
        err("foo"),
        (0, 'f', "The timezone could not be found in the database")
    );
    assert_eq!(
        err("2010-10-04 foo"),
        (11, 'f', "The timezone could not be found in the database")
    );
    assert_eq!(err("#"), (0, '#', "Unexpected character"));
    assert_eq!(err("25:00"), (0, '2', "Unexpected character"));
    assert_eq!(err("13pm"), (0, '1', "Unexpected character"));
    assert_eq!(
        err("13:00 UTC UTC").2,
        "The timezone could not be found in the database"
    );
    assert_eq!(err("2010-").1, '\0');
    assert_eq!(err("next foo").0, 0);
    assert_eq!(err("5 foo").0, 0);
    assert_eq!(err("@").1, '@');
    assert_eq!(err("13:00 +99:99").0, 6);
    assert_eq!(err("1234567").0, 0);
}

#[test]
fn iso_week_compact_and_nth_weekday_forms() {
    use crate::ext::core::date::relative::Relative;
    let p = parse("2010-W40-3").expect("week day");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(6)));
    let p = parse("2010W401").expect("compact week");
    assert_eq!((p.year, p.month, p.day), (Some(2010), Some(10), Some(4)));
    assert!(parse("2010-W4").is_err());
    let p = parse("20101004T1530").expect("compact datetime");
    assert_eq!(p.time, Some((15, 30, 0, 0)));
    assert!(parse("20101004T15").is_err());
    assert!(parse("2024-13-01").is_err());
    let p = parse("first monday of next month").expect("nth");
    assert_eq!(p.rel.nth_weekday, Some((1, 1)));
    let p = parse("last friday of").expect("last nth");
    assert_eq!(p.rel.nth_weekday, Some((-1, 5)));
    assert!(parse("first foo of").is_err());
    assert!(parse("monday next week").expect("week").rel.week_relative);
    let _ = Relative::default();
}
