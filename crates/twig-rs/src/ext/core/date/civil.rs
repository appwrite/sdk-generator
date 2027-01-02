//! Proleptic Gregorian calendar arithmetic with PHP's `mktime()`-style overflow normalisation
//! (month 13 is January of the next year, day 0 the last day of the previous month).

/// English month names.
pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// English day names, Sunday first.
pub const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// Microseconds per second.
pub const MICROS: i64 = 1_000_000;

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm); `m` in `1..=12`.
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The civil date of a day number: `(year, month, day)`.
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

/// Whether `y` is a Gregorian leap year.
pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// The number of days of month `m` (1-12) in year `y`.
pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        2 if is_leap(y) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Day of the week, `0` = Sunday.
pub fn weekday(days: i64) -> i64 {
    (days + 4).rem_euclid(7)
}

/// A broken-down local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Local {
    /// The year.
    pub year: i64,
    /// The month (1-12).
    pub month: i64,
    /// The day of the month.
    pub day: i64,
    /// The hour (0-23).
    pub hour: i64,
    /// The minute.
    pub minute: i64,
    /// The second.
    pub second: i64,
    /// The microseconds.
    pub micro: i64,
}

impl Local {
    /// Normalises out-of-range fields like PHP does.
    pub fn new(year: i64, month: i64, day: i64, h: i64, mi: i64, s: i64, us: i64) -> Local {
        let m0 = month - 1;
        let year = year + m0.div_euclid(12);
        let month = m0.rem_euclid(12) + 1;
        let days = days_from_civil(year, month, 1) + day - 1;
        let total = h * 3600 + mi * 60 + s;
        let total_us = total * MICROS + us;
        let days = days + total_us.div_euclid(86_400 * MICROS);
        let rem = total_us.rem_euclid(86_400 * MICROS);
        let (y, m, d) = civil_from_days(days);
        let secs = rem / MICROS;
        Local {
            year: y,
            month: m,
            day: d,
            hour: secs / 3600,
            minute: secs % 3600 / 60,
            second: secs % 60,
            micro: rem % MICROS,
        }
    }

    /// Seconds since the epoch if the local time were UTC.
    pub fn as_utc_seconds(&self) -> i64 {
        self.days() * 86_400 + self.hour * 3600 + self.minute * 60 + self.second
    }

    /// Days since 1970-01-01.
    pub fn days(&self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// From seconds since the epoch if the local time were UTC.
    pub fn from_utc_seconds(secs: i64, micro: i64) -> Local {
        let days = secs.div_euclid(86_400);
        let rem = secs.rem_euclid(86_400);
        let (y, m, d) = civil_from_days(days);
        Local {
            year: y,
            month: m,
            day: d,
            hour: rem / 3600,
            minute: rem % 3600 / 60,
            second: rem % 60,
            micro,
        }
    }

    /// The weekday, 0 = Sunday.
    pub fn weekday(&self) -> i64 {
        weekday(self.days())
    }

    /// `(ISO-8601 year, ISO week number)`.
    pub fn iso_week(&self) -> (i64, i64) {
        let wd = (self.weekday() + 6) % 7; // Monday = 0
        let thursday = self.days() - wd + 3;
        let (y, _, _) = civil_from_days(thursday);
        let jan1 = days_from_civil(y, 1, 1);
        (y, (thursday - jan1) / 7 + 1)
    }

    /// Zero-based day of the year.
    pub fn day_of_year(&self) -> i64 {
        self.days() - days_from_civil(self.year, 1, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_and_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        for z in [-800_000, -1, 0, 1, 11_000, 19_000, 2_932_896] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(weekday(0), 4);
        assert_eq!(weekday(-1), 3);
    }

    #[test]
    fn month_lengths() {
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(1900, 2), 28);
        assert_eq!(days_in_month(2000, 2), 29);
        assert_eq!(days_in_month(2023, 4), 30);
        assert_eq!(days_in_month(2023, 12), 31);
    }

    #[test]
    fn fields_overflow_like_mktime() {
        let l = Local::new(2010, 13, 1, 0, 0, 0, 0);
        assert_eq!((l.year, l.month, l.day), (2011, 1, 1));
        let l = Local::new(2010, 1, 0, 25, 61, 61, 0);
        assert_eq!((l.year, l.month, l.day), (2010, 1, 1));
        assert_eq!((l.hour, l.minute, l.second), (2, 2, 1));
        let l = Local::new(2010, 1, 31 + 30, 0, 0, 0, 0);
        assert_eq!((l.month, l.day), (3, 2));
        let l = Local::new(2010, 0, 1, 0, 0, -1, -1);
        assert_eq!(
            (l.year, l.month, l.day, l.second, l.micro),
            (2009, 11, 30, 58, 999_999)
        );
    }

    #[test]
    fn seconds_conversion_and_weekday() {
        let l = Local::new(2010, 10, 4, 13, 45, 0, 0);
        assert_eq!(l.as_utc_seconds(), 1_286_199_900);
        assert_eq!(
            Local::from_utc_seconds(1_286_199_900, 5),
            Local { micro: 5, ..l }
        );
        assert_eq!(l.weekday(), 1);
        assert_eq!(Local::from_utc_seconds(-189_291_360, 0).year, 1964);
    }

    #[test]
    fn iso_weeks_and_day_of_year() {
        let w = |y, m, d| Local::new(y, m, d, 0, 0, 0, 0).iso_week();
        assert_eq!(w(2010, 1, 3), (2009, 53));
        assert_eq!(w(2010, 1, 4), (2010, 1));
        assert_eq!(w(2012, 12, 31), (2013, 1));
        assert_eq!(w(2020, 12, 31), (2020, 53));
        assert_eq!(Local::new(2024, 12, 31, 0, 0, 0, 0).day_of_year(), 365);
        assert_eq!(Local::new(2024, 1, 1, 0, 0, 0, 0).day_of_year(), 0);
    }
}
