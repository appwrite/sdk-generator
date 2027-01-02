//! `DateTime::format()`: PHP's `date()` format table, ported by hand.

use super::civil::{DAY_NAMES, Local, MONTH_NAMES, days_in_month, is_leap};
use super::zone::{Zone, format_offset};
use std::fmt::Write as _;

fn suffix(day: i64) -> &'static str {
    match (day % 10, day % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

/// `p`: like `P`, but `Z` for a zero offset.
fn offset_z(offset: i64) -> String {
    if offset == 0 {
        "Z".to_owned()
    } else {
        format_offset(offset, true)
    }
}

fn escaped(text: &str) -> String {
    text.chars().flat_map(|c| ['\\', c]).collect()
}

fn whole_minutes(offset: i64) -> i64 {
    offset - offset % 60
}

/// Formats an instant (`ts` seconds plus `micro`) in `zone`.
pub fn format_date(fmt: &str, ts: i64, micro: i64, zone: &Zone) -> String {
    let info = zone.info_at(ts);
    let l = Local::from_utc_seconds(ts + info.offset, micro);
    let mut out = String::with_capacity(fmt.len() * 2);
    let mut chars = fmt.chars();
    while let Some(ch) = chars.next() {
        match ch {
            'd' => {
                let _ = write!(out, "{:02}", l.day);
            }
            'D' => out.push_str(&DAY_NAMES[l.weekday() as usize][..3]),
            'j' => {
                let _ = write!(out, "{}", l.day);
            }
            'l' => out.push_str(DAY_NAMES[l.weekday() as usize]),
            'N' => {
                let _ = write!(out, "{}", if l.weekday() == 0 { 7 } else { l.weekday() });
            }
            'S' => out.push_str(suffix(l.day)),
            'w' => {
                let _ = write!(out, "{}", l.weekday());
            }
            'z' => {
                let _ = write!(out, "{}", l.day_of_year());
            }
            'W' => {
                let _ = write!(out, "{:02}", l.iso_week().1);
            }
            'F' => out.push_str(MONTH_NAMES[(l.month - 1) as usize]),
            'm' => {
                let _ = write!(out, "{:02}", l.month);
            }
            'M' => out.push_str(&MONTH_NAMES[(l.month - 1) as usize][..3]),
            'n' => {
                let _ = write!(out, "{}", l.month);
            }
            't' => {
                let _ = write!(out, "{}", days_in_month(l.year, l.month));
            }
            'L' => out.push(if is_leap(l.year) { '1' } else { '0' }),
            'o' => {
                let _ = write!(out, "{}", l.iso_week().0);
            }
            'Y' => {
                if l.year < 0 {
                    let _ = write!(out, "-{:04}", -l.year);
                } else {
                    let _ = write!(out, "{:04}", l.year);
                }
            }
            'y' => {
                let _ = write!(out, "{:02}", l.year % 100);
            }
            'X' => {
                let _ = write!(
                    out,
                    "{}{:04}",
                    if l.year < 0 { '-' } else { '+' },
                    l.year.abs()
                );
            }
            'x' => {
                if l.year < 0 || l.year > 9999 {
                    let _ = write!(
                        out,
                        "{}{:04}",
                        if l.year < 0 { '-' } else { '+' },
                        l.year.abs()
                    );
                } else {
                    let _ = write!(out, "{:04}", l.year);
                }
            }
            'a' => out.push_str(if l.hour < 12 { "am" } else { "pm" }),
            'A' => out.push_str(if l.hour < 12 { "AM" } else { "PM" }),
            'B' => {
                let mut x = ((ts % 86_400) + 3600) * 10;
                if x < 0 {
                    x += 864_000;
                }
                let _ = write!(out, "{:03}", (x / 864) % 1000);
            }
            'g' => {
                let _ = write!(out, "{}", if l.hour % 12 == 0 { 12 } else { l.hour % 12 });
            }
            'G' => {
                let _ = write!(out, "{}", l.hour);
            }
            'h' => {
                let _ = write!(
                    out,
                    "{:02}",
                    if l.hour % 12 == 0 { 12 } else { l.hour % 12 }
                );
            }
            'H' => {
                let _ = write!(out, "{:02}", l.hour);
            }
            'i' => {
                let _ = write!(out, "{:02}", l.minute);
            }
            's' => {
                let _ = write!(out, "{:02}", l.second);
            }
            'u' => {
                let _ = write!(out, "{:06}", l.micro);
            }
            'v' => {
                let _ = write!(out, "{:03}", l.micro / 1000);
            }
            'e' => out.push_str(zone.name()),
            'I' => out.push(if info.dst { '1' } else { '0' }),
            'O' => out.push_str(&format_offset(whole_minutes(info.offset), false)),
            'P' => out.push_str(&format_offset(whole_minutes(info.offset), true)),
            'p' => out.push_str(&offset_z(info.offset)),
            'T' => out.push_str(&info.abbreviation),
            'Z' => {
                let _ = write!(out, "{}", info.offset);
            }
            // `c` and `r` print the year as `%04d`: the sign counts towards the width.
            'c' => out.push_str(&format_date(
                &format!("{}-m-d\\TH:i:sP", escaped(&format!("{:04}", l.year))),
                ts,
                micro,
                zone,
            )),
            'r' => out.push_str(&format_date(
                &format!("D, d M {} H:i:s O", escaped(&format!("{:04}", l.year))),
                ts,
                micro,
                zone,
            )),
            'U' => out.push_str(&ts.to_string()),
            '\\' => {
                // A trailing backslash prints the C string terminator, like PHP.
                out.push(chars.next().unwrap_or('\0'));
            }
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TS: i64 = 1_286_199_900; // 2010-10-04 13:45:00 UTC (a Monday)

    fn f(fmt: &str) -> String {
        format_date(fmt, TS, 123_456, &Zone::utc())
    }

    #[test]
    fn day_month_year_characters() {
        assert_eq!(f("d D j l N S w z W"), "04 Mon 4 Monday 1 th 1 276 40");
        assert_eq!(
            f("F m M n t L o Y y"),
            "October 10 Oct 10 31 0 2010 2010 10"
        );
    }

    #[test]
    fn time_characters() {
        assert_eq!(f("a A g G h H i s"), "pm PM 1 13 01 13 45 00");
        assert_eq!(f("u v B U"), "123456 123 614 1286199900");
        assert_eq!(f("\\Y\\m Y"), "Ym 2010");
        assert_eq!(f("x\\"), "2010\0");
    }

    #[test]
    fn zone_characters() {
        let paris = Zone::parse("Europe/Paris").expect("zone");
        let g = |fmt: &str| format_date(fmt, TS, 0, &paris);
        assert_eq!(
            g("e I O P p T Z"),
            "Europe/Paris 1 +0200 +02:00 +02:00 CEST 7200"
        );
        assert_eq!(g("c"), "2010-10-04T15:45:00+02:00");
        assert_eq!(g("r"), "Mon, 04 Oct 2010 15:45:00 +0200");
        assert_eq!(f("p T"), "Z UTC");
    }

    #[test]
    fn ordinals_and_twelve_hour_clock() {
        let day = |d: i64| {
            format_date(
                "jS",
                Local::new(2010, 1, d, 0, 0, 0, 0).as_utc_seconds(),
                0,
                &Zone::utc(),
            )
        };
        assert_eq!(
            [1, 2, 3, 4, 11, 12, 13, 21, 22, 23, 31].map(day),
            [
                "1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "22nd", "23rd", "31st"
            ]
        );
        let h = |hour: i64| format_date("g h A", hour * 3600, 0, &Zone::utc());
        assert_eq!([0, 12, 13].map(h), ["12 12 AM", "12 12 PM", "1 01 PM"]);
    }

    #[test]
    fn years_outside_four_digits() {
        let y = |secs: i64| format_date("Y y", secs, 0, &Zone::utc());
        assert_eq!(
            y(Local::new(42, 1, 1, 0, 0, 0, 0).as_utc_seconds()),
            "0042 42"
        );
        assert_eq!(
            y(Local::new(-5, 1, 1, 0, 0, 0, 0).as_utc_seconds()),
            "-0005 -5"
        );
        assert_eq!(format_date("B", -3601, 0, &Zone::utc()), "999");
    }
}
