//! Relative time units and their application (timelib's `do_adjust_relative`).

use super::civil::{Local, civil_from_days, days_in_month};

/// Which end of the month `first day of` / `last day of` selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayOf {
    /// The first occurrence.
    First,
    /// The last occurrence.
    Last,
}

/// A weekday target; `weekday_behavior` is timelib's flag (`1`: today counts, `0`: strictly after/before).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeekdayRel {
    /// The weekday, 0 = Sunday.
    pub weekday: i64,
    /// PHP's weekday behaviour flag.
    pub behavior: i64,
}

/// The relative part of a parsed time string.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Relative {
    /// Years to add.
    pub year: i64,
    /// Months to add.
    pub month: i64,
    /// Days to add.
    pub day: i64,
    /// Hours to add.
    pub hour: i64,
    /// Minutes to add.
    pub minute: i64,
    /// Seconds to add.
    pub second: i64,
    /// Microseconds to add.
    pub micro: i64,
    /// A weekday adjustment such as `next monday`.
    pub weekday: Option<WeekdayRel>,
    /// A `first/last day of` adjustment.
    pub day_of: Option<DayOf>,
    /// `first monday of`: `(n, weekday)` with `n` in `1..=5`, or `-1` for `last`.
    pub nth_weekday: Option<(i64, i64)>,
    /// Set by `this/next/last week`: weekday names then resolve inside that week (timelib's
    /// `weekday_behavior` 2).
    pub week_relative: bool,
    arithmetic_overflow: bool,
}

fn checked_days_from_civil(year: i64, month: i64) -> Option<i64> {
    let year = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let month_prime = month.checked_add(9)?.rem_euclid(12);
    let day_of_year = 153i64.checked_mul(month_prime)?.checked_add(2)? / 5;
    let day_of_era = year_of_era
        .checked_mul(365)?
        .checked_add(year_of_era / 4)?
        .checked_sub(year_of_era / 100)?
        .checked_add(day_of_year)?;
    era.checked_mul(146_097)?
        .checked_add(day_of_era)?
        .checked_sub(719_468)
}

fn normalize_date(year: i64, month: i64, day: i64) -> Option<(i64, i64, i64)> {
    let month0 = month.checked_sub(1)?;
    let year = year.checked_add(month0.div_euclid(12))?;
    let month = month0.rem_euclid(12).checked_add(1)?;
    let days = checked_days_from_civil(year, month)?
        .checked_add(day)?
        .checked_sub(1)?;
    if days < i64::MIN.div_euclid(86_400) || days > i64::MAX.div_euclid(86_400) {
        return None;
    }
    days.checked_add(719_468)?;
    Some(civil_from_days(days))
}

impl Relative {
    /// `ago`: negates every relative field.
    pub fn negate(&mut self) {
        let mut overflow = false;
        for v in [
            &mut self.year,
            &mut self.month,
            &mut self.day,
            &mut self.hour,
            &mut self.minute,
            &mut self.second,
            &mut self.micro,
        ] {
            match v.checked_neg() {
                Some(n) => *v = n,
                None => overflow = true,
            }
        }
        self.arithmetic_overflow |= overflow;
    }

    /// Whether no adjustment is set.
    pub fn is_empty(&self) -> bool {
        *self == Relative::default()
    }

    /// Adds `amount` of `unit` (a weekday name is handled by the caller).
    pub fn add_unit(&mut self, unit: Unit, amount: i64) {
        let factor = match unit {
            Unit::Milli => 1000,
            Unit::Week => 7,
            Unit::Fortnight => 14,
            _ => 1,
        };
        let Some(amount) = amount.checked_mul(factor) else {
            self.arithmetic_overflow = true;
            return;
        };
        let current = match unit {
            Unit::Micro | Unit::Milli => self.micro,
            Unit::Second => self.second,
            Unit::Minute => self.minute,
            Unit::Hour => self.hour,
            Unit::Day | Unit::Week | Unit::Fortnight => self.day,
            Unit::Month => self.month,
            Unit::Year => self.year,
        };
        let Some(sum) = current.checked_add(amount) else {
            self.arithmetic_overflow = true;
            return;
        };
        match unit {
            Unit::Micro | Unit::Milli => self.micro = sum,
            Unit::Second => self.second = sum,
            Unit::Minute => self.minute = sum,
            Unit::Hour => self.hour = sum,
            Unit::Day | Unit::Week | Unit::Fortnight => self.day = sum,
            Unit::Month => self.month = sum,
            Unit::Year => self.year = sum,
        }
    }

    /// Applies the calendar part (years, months, days, weekday, `first/last day of`) to a local
    /// time. Hours, minutes, seconds and micros are added to the instant by the caller.
    pub fn apply_calendar(&self, l: Local) -> Option<Local> {
        if self.arithmetic_overflow {
            return None;
        }
        let (mut y, mut m, mut d) = (l.year, l.month, l.day);
        if let Some(w) = self.weekday {
            (y, m, d) = normalize_date(y, m, d)?;
            let current = Local::new(y, m, d, 0, 0, 0, 0).weekday();
            let mut diff = w.weekday.checked_sub(current)?;
            if self.week_relative {
                // Sunday ends the week: shift the target (or the current day) by a week.
                let mut target = w.weekday;
                if current == 0 && target != 0 {
                    target = target.checked_sub(7)?;
                }
                if target == 0 && current != 0 {
                    target = 7;
                }
                diff = target.checked_sub(current)?;
            } else if (self.day < 0 && diff < 0)
                || (self.day >= 0 && diff <= w.behavior.checked_neg()?)
            {
                diff = diff.checked_add(7)?;
            }
            d = d.checked_add(diff)?;
            (y, m, d) = normalize_date(y, m, d)?;
        }
        y = y.checked_add(self.year)?;
        m = m.checked_add(self.month)?;
        d = d.checked_add(self.day)?;
        match self.day_of {
            Some(DayOf::First) => d = 1,
            Some(DayOf::Last) => {
                // `last day of`: day 0 of the following month, after the month arithmetic.
                (y, m, _) = normalize_date(y, m, 1)?;
                d = days_in_month(y, m);
            }
            None => {}
        }
        if let Some((nth, wanted)) = self.nth_weekday {
            // Day 1 of the (already shifted) month, then the nth `wanted` weekday.
            (y, m, _) = normalize_date(y, m, 1)?;
            let first = Local::new(y, m, 1, 0, 0, 0, 0);
            if nth > 0 {
                let diff = wanted
                    .checked_sub(first.weekday())?
                    .checked_add(7)?
                    .rem_euclid(7);
                d = 1i64
                    .checked_add(diff)?
                    .checked_add(nth.checked_sub(1)?.checked_mul(7)?)?;
            } else {
                let last = days_in_month(y, m);
                let last_day = Local::new(y, m, last, 0, 0, 0, 0);
                let back = last_day
                    .weekday()
                    .checked_sub(wanted)?
                    .checked_add(7)?
                    .rem_euclid(7);
                d = last.checked_sub(back)?;
            }
        }
        let (year, month, day) = normalize_date(y, m, d)?;
        Some(Local {
            year,
            month,
            day,
            hour: l.hour,
            minute: l.minute,
            second: l.second,
            micro: l.micro,
        })
    }
}

/// A relative time unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Microseconds.
    Micro,
    /// Milliseconds.
    Milli,
    /// Seconds.
    Second,
    /// Minutes.
    Minute,
    /// Hours.
    Hour,
    /// Days.
    Day,
    /// Weeks.
    Week,
    /// Fortnights (two weeks).
    Fortnight,
    /// Months.
    Month,
    /// Years.
    Year,
}

/// Tests tokens against the parser's ASCII-insensitive vocabulary without allocating.
fn matches_word(word: &str, candidates: &[&str]) -> bool {
    candidates
        .iter()
        .any(|candidate| word.eq_ignore_ascii_case(candidate))
}

/// Looks up a unit word (`days`, `min`, `fortnight`, ...).
pub fn unit_of(word: &str) -> Option<Unit> {
    Some(
        if matches_word(
            word,
            &[
                "usec",
                "usecs",
                "microsecond",
                "microseconds",
                "µs",
                "µsec",
                "µsecs",
            ],
        ) {
            Unit::Micro
        } else if matches_word(
            word,
            &["msec", "msecs", "millisecond", "milliseconds", "ms"],
        ) {
            Unit::Milli
        } else if matches_word(word, &["sec", "secs", "second", "seconds"]) {
            Unit::Second
        } else if matches_word(word, &["min", "mins", "minute", "minutes"]) {
            Unit::Minute
        } else if matches_word(word, &["hour", "hours"]) {
            Unit::Hour
        } else if matches_word(word, &["day", "days"]) {
            Unit::Day
        } else if matches_word(word, &["week", "weeks"]) {
            Unit::Week
        } else if matches_word(
            word,
            &["fortnight", "fortnights", "forthnight", "forthnights"],
        ) {
            Unit::Fortnight
        } else if matches_word(word, &["month", "months"]) {
            Unit::Month
        } else if matches_word(word, &["year", "years"]) {
            Unit::Year
        } else {
            return None;
        },
    )
}

/// A weekday name (`mon`, `tuesday`, ...) as `0..=6` with Sunday = 0.
pub fn weekday_of(word: &str) -> Option<i64> {
    Some(if matches_word(word, &["sun", "sunday"]) {
        0
    } else if matches_word(word, &["mon", "monday"]) {
        1
    } else if matches_word(word, &["tue", "tues", "tuesday"]) {
        2
    } else if matches_word(word, &["wed", "wednesday"]) {
        3
    } else if matches_word(word, &["thu", "thur", "thurs", "thursday"]) {
        4
    } else if matches_word(word, &["fri", "friday"]) {
        5
    } else if matches_word(word, &["sat", "saturday"]) {
        6
    } else {
        return None;
    })
}

/// A month name (`jan`, `september`, ...) as `1..=12`.
pub fn month_of(word: &str) -> Option<i64> {
    Some(if matches_word(word, &["jan", "january"]) {
        1
    } else if matches_word(word, &["feb", "february"]) {
        2
    } else if matches_word(word, &["mar", "march"]) {
        3
    } else if matches_word(word, &["apr", "april"]) {
        4
    } else if matches_word(word, &["may"]) {
        5
    } else if matches_word(word, &["jun", "june"]) {
        6
    } else if matches_word(word, &["jul", "july"]) {
        7
    } else if matches_word(word, &["aug", "august"]) {
        8
    } else if matches_word(word, &["sep", "sept", "september"]) {
        9
    } else if matches_word(word, &["oct", "october"]) {
        10
    } else if matches_word(word, &["nov", "november"]) {
        11
    } else if matches_word(word, &["dec", "december"]) {
        12
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(y: i64, m: i64, d: i64) -> Local {
        Local::new(y, m, d, 10, 20, 30, 0)
    }

    fn apply(r: &Relative, l: Local) -> Local {
        r.apply_calendar(l).expect("valid calendar adjustment")
    }

    fn ymd(l: Local) -> (i64, i64, i64) {
        (l.year, l.month, l.day)
    }

    #[test]
    fn month_arithmetic_overflows_like_php() {
        let mut r = Relative::default();
        r.add_unit(Unit::Month, 1);
        assert_eq!(ymd(apply(&r, at(2010, 1, 31))), (2010, 3, 3));
        let mut r = Relative::default();
        r.add_unit(Unit::Year, -1);
        r.add_unit(Unit::Week, 1);
        assert_eq!(ymd(apply(&r, at(2012, 2, 29))), (2011, 3, 8));
        assert_eq!(apply(&r, at(2012, 2, 29)).hour, 10);
    }

    #[test]
    fn weekday_targets() {
        let target = |weekday, behavior, days| {
            let r = Relative {
                weekday: Some(WeekdayRel { weekday, behavior }),
                day: days,
                ..Relative::default()
            };
            ymd(apply(&r, at(2010, 10, 4)))
        };
        assert_eq!(target(1, 1, 0), (2010, 10, 4)); // `monday`
        assert_eq!(target(1, 0, 0), (2010, 10, 11)); // `next monday`
        assert_eq!(target(3, 0, 0), (2010, 10, 6)); // `next wednesday`
        assert_eq!(target(1, 0, -7), (2010, 9, 27)); // `last monday`
        assert_eq!(target(5, 0, -7), (2010, 10, 1)); // `last friday`
        assert_eq!(target(0, 0, 0), (2010, 10, 10)); // `next sunday`
    }

    #[test]
    fn first_and_last_day_of() {
        let mut r = Relative {
            day_of: Some(DayOf::First),
            ..Relative::default()
        };
        r.add_unit(Unit::Month, 1);
        assert_eq!(ymd(apply(&r, at(2010, 1, 31))), (2010, 2, 1));
        let mut r = Relative {
            day_of: Some(DayOf::Last),
            ..Relative::default()
        };
        assert_eq!(ymd(apply(&r, at(2010, 2, 5))), (2010, 2, 28));
        r.add_unit(Unit::Month, 1);
        assert_eq!(ymd(apply(&r, at(2010, 1, 31))), (2010, 2, 28));
        assert_eq!(ymd(apply(&r, at(2010, 12, 15))), (2011, 1, 31));
    }

    #[test]
    fn overflowed_units_are_rejected() {
        let mut r = Relative::default();
        r.add_unit(Unit::Week, i64::MAX);
        assert!(r.apply_calendar(at(2010, 1, 1)).is_none());

        let mut r = Relative {
            day: i64::MIN,
            ..Default::default()
        };
        r.negate();
        assert!(r.apply_calendar(at(2010, 1, 1)).is_none());
    }

    #[test]
    fn negation_and_emptiness() {
        let mut r = Relative::default();
        assert!(r.is_empty());
        r.add_unit(Unit::Day, 2);
        r.add_unit(Unit::Hour, 1);
        r.add_unit(Unit::Fortnight, 1);
        r.add_unit(Unit::Micro, 5);
        r.add_unit(Unit::Milli, 2);
        r.add_unit(Unit::Second, 3);
        r.add_unit(Unit::Minute, 4);
        r.negate();
        assert_eq!(
            (r.day, r.hour, r.micro, r.second, r.minute),
            (-16, -1, -2005, -3, -4)
        );
        assert!(!r.is_empty());
    }

    #[test]
    fn word_tables() {
        assert_eq!(unit_of("fortnights"), Some(Unit::Fortnight));
        assert_eq!(unit_of("mins"), Some(Unit::Minute));
        assert_eq!(unit_of("bogus"), None);
        assert_eq!(weekday_of("thurs"), Some(4));
        assert_eq!(weekday_of("x"), None);
        assert_eq!(month_of("sept"), Some(9));
        assert_eq!(month_of("x"), None);
    }
}
