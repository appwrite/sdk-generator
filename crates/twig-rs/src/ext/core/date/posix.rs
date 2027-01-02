use super::civil::{civil_from_days, days_from_civil, days_in_month, is_leap, weekday};

#[derive(Debug, Clone)]
struct Rule {
    date: RuleDate,
    seconds: i32,
}

#[derive(Debug, Clone)]
enum RuleDate {
    Month { month: i64, week: i64, weekday: i64 },
    JulianNoLeap(i64),
    DayOfYear(i64),
}

#[derive(Debug, Clone)]
pub(super) struct PosixTz {
    standard: (String, i32),
    daylight: Option<(String, i32)>,
    rules: Option<(Rule, Rule)>,
}

pub(super) fn parse_posix(input: &str) -> Result<PosixTz, String> {
    let mut parser = PosixParser {
        bytes: input.as_bytes(),
        at: 0,
    };
    let standard = parser.abbreviation()?;
    let standard_offset = parser.offset(true)?;
    if parser.at == parser.bytes.len() {
        return Ok(PosixTz {
            standard: (standard, standard_offset),
            daylight: None,
            rules: None,
        });
    }
    let daylight = parser.abbreviation()?;
    let daylight_offset = if parser
        .peek()
        .is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-'))
    {
        parser.offset(true)?
    } else {
        standard_offset.saturating_add(3600)
    };
    let rules = if parser.take(b',') {
        let start = parser.rule()?;
        parser.expect(b',')?;
        Some((start, parser.rule()?))
    } else {
        None
    };
    if parser.at != parser.bytes.len() {
        return Err("invalid POSIX TZ string".to_owned());
    }
    Ok(PosixTz {
        standard: (standard, standard_offset),
        daylight: Some((daylight, daylight_offset)),
        rules,
    })
}

struct PosixParser<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl PosixParser<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn take(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, byte: u8) -> Result<(), String> {
        self.take(byte)
            .then_some(())
            .ok_or_else(|| "invalid POSIX TZ rule".to_owned())
    }

    fn digits(&mut self) -> Result<i64, String> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        if self.at == start {
            return Err("expected POSIX TZ number".to_owned());
        }
        std::str::from_utf8(&self.bytes[start..self.at])
            .map_err(|_| "invalid POSIX TZ number".to_owned())?
            .parse()
            .map_err(|_| "invalid POSIX TZ number".to_owned())
    }

    fn abbreviation(&mut self) -> Result<String, String> {
        let bytes = if self.take(b'<') {
            let start = self.at;
            while self.peek().is_some_and(|byte| byte != b'>') {
                self.at += 1;
            }
            if self.at == start {
                return Err("empty POSIX TZ abbreviation".to_owned());
            }
            let bytes = &self.bytes[start..self.at];
            self.expect(b'>')?;
            bytes
        } else {
            let start = self.at;
            while self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
                self.at += 1;
            }
            let bytes = &self.bytes[start..self.at];
            if bytes.len() < 3 {
                return Err("invalid POSIX TZ abbreviation".to_owned());
            }
            bytes
        };
        if bytes
            .iter()
            .any(|byte| !(byte.is_ascii_alphanumeric() || matches!(*byte, b'+' | b'-')))
        {
            return Err("invalid POSIX TZ abbreviation".to_owned());
        }
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|_| "invalid POSIX TZ abbreviation".to_owned())
    }

    fn offset(&mut self, invert: bool) -> Result<i32, String> {
        let sign = match self.peek() {
            Some(b'-') => {
                self.at += 1;
                -1i64
            }
            Some(b'+') => {
                self.at += 1;
                1
            }
            _ => 1,
        };
        let hours = self.digits()?;
        let minutes = if self.take(b':') { self.digits()? } else { 0 };
        let seconds = if self.take(b':') { self.digits()? } else { 0 };
        if hours > if invert { 24 } else { 167 } || minutes > 59 || seconds > 59 {
            return Err("invalid POSIX TZ offset".to_owned());
        }
        i32::try_from(sign * (hours * 3600 + minutes * 60 + seconds) * if invert { -1 } else { 1 })
            .map_err(|_| "invalid POSIX TZ offset".to_owned())
    }

    fn rule(&mut self) -> Result<Rule, String> {
        let date = if self.take(b'M') {
            let month = self.digits()?;
            self.expect(b'.')?;
            let week = self.digits()?;
            self.expect(b'.')?;
            let weekday = self.digits()?;
            if !(1..=12).contains(&month) || !(1..=5).contains(&week) || weekday > 6 {
                return Err("invalid POSIX month rule".to_owned());
            }
            RuleDate::Month {
                month,
                week,
                weekday,
            }
        } else if self.take(b'J') {
            let day = self.digits()?;
            if !(1..=365).contains(&day) {
                return Err("invalid POSIX Julian rule".to_owned());
            }
            RuleDate::JulianNoLeap(day)
        } else {
            let day = self.digits()?;
            if day > 365 {
                return Err("invalid POSIX day-of-year rule".to_owned());
            }
            RuleDate::DayOfYear(day)
        };
        let seconds = if self.take(b'/') {
            self.offset(false)?
        } else {
            7200
        };
        Ok(Rule { date, seconds })
    }
}

impl PosixTz {
    pub(super) fn offsets(&self) -> impl Iterator<Item = i64> + '_ {
        std::iter::once(i64::from(self.standard.1))
            .chain(self.daylight.iter().map(|(_, offset)| i64::from(*offset)))
    }

    fn rule_local(rule: &Rule, year: i64) -> i64 {
        let day = match rule.date {
            RuleDate::Month {
                month,
                week,
                weekday: wanted,
            } => {
                let first = days_from_civil(year, month, 1);
                let mut day = 1 + (wanted - weekday(first)).rem_euclid(7) + (week - 1) * 7;
                if day > days_in_month(year, month) {
                    day -= 7;
                }
                days_from_civil(year, month, day)
            }
            RuleDate::JulianNoLeap(day) => {
                days_from_civil(year, 1, 1) + day - 1 + i64::from(is_leap(year) && day >= 60)
            }
            RuleDate::DayOfYear(day) => days_from_civil(year, 1, 1) + day,
        };
        day.saturating_mul(86_400)
            .saturating_add(i64::from(rule.seconds))
    }

    pub(super) fn transitions_in(&self, year: i64) -> Option<[(i64, i64, i64, bool); 2]> {
        let (daylight, (start, end)) = (self.daylight.as_ref()?, self.rules.as_ref()?);
        Some([
            (
                Self::rule_local(start, year).saturating_sub(i64::from(self.standard.1)),
                i64::from(self.standard.1),
                i64::from(daylight.1),
                true,
            ),
            (
                Self::rule_local(end, year).saturating_sub(i64::from(daylight.1)),
                i64::from(daylight.1),
                i64::from(self.standard.1),
                false,
            ),
        ])
    }

    fn is_dst_at(&self, timestamp: i64) -> bool {
        let Some((_, _)) = &self.daylight else {
            return false;
        };
        if self.rules.is_none() {
            return false;
        }
        let (year, _, _) = civil_from_days(timestamp.div_euclid(86_400));
        let mut latest: Option<(i64, bool)> = None;
        for candidate_year in [year.saturating_sub(1), year, year.saturating_add(1)] {
            if let Some(events) = self.transitions_in(candidate_year) {
                for (at, _, _, dst) in events {
                    if at <= timestamp && latest.is_none_or(|(old, _)| at > old) {
                        latest = Some((at, dst));
                    }
                }
            }
        }
        latest.is_some_and(|(_, dst)| dst)
    }

    pub(super) fn offset_at(&self, timestamp: i64) -> i32 {
        if self.is_dst_at(timestamp) {
            self.daylight
                .as_ref()
                .map_or(self.standard.1, |(_, offset)| *offset)
        } else {
            self.standard.1
        }
    }

    pub(super) fn info_at(&self, timestamp: i64) -> (String, i32, bool) {
        if self.is_dst_at(timestamp)
            && let Some((name, offset)) = &self.daylight
        {
            (name.clone(), *offset, true)
        } else {
            (self.standard.0.clone(), self.standard.1, false)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::core::date::tzif_test_support::tzif;

    fn seconds(year: i64, month: i64, day: i64, hour: i64) -> i64 {
        days_from_civil(year, month, day) * 86_400 + hour * 3600
    }

    fn assert_transition(tz: &PosixTz, at: i64, before: i32, after: i32) {
        assert_eq!(tz.offset_at(at - 1), before);
        assert_eq!(tz.offset_at(at), after);
        assert_eq!(tz.offset_at(at + 1), after);
    }

    #[test]
    fn julian_and_day_of_year_rules_resolve_leap_and_common_years() {
        let cases = [
            ("STD0DST,J60/0,300/0", 2024, seconds(2024, 3, 1, 0)),
            ("STD0DST,59/0,300/0", 2024, seconds(2024, 2, 29, 0)),
            ("STD0DST,J60/0,300/0", 2023, seconds(2023, 3, 1, 0)),
            ("STD0DST,59/0,300/0", 2023, seconds(2023, 3, 1, 0)),
        ];
        for (rule, year, transition) in cases {
            let tz = parse_posix(rule).expect("valid POSIX TZ rule");
            assert_transition(&tz, transition, 0, 3600);
            let (transition_year, _, _) = civil_from_days(transition.div_euclid(86_400));
            assert_eq!(transition_year, year);
        }
    }

    #[test]
    fn southern_rules_span_the_year_boundary() {
        let tz = parse_posix("STD-10DST-11,M10.1.0,M4.1.0").expect("valid southern TZ rule");
        assert_eq!(tz.offset_at(seconds(2024, 2, 1, 0)), 39_600);
        assert_eq!(tz.offset_at(seconds(2024, 6, 1, 0)), 36_000);
        assert_eq!(tz.offset_at(seconds(2024, 11, 1, 0)), 39_600);
        let transitions = tz.transitions_in(2024).expect("DST transitions");
        assert_transition(&tz, transitions[0].0, 36_000, 39_600);
        assert_transition(&tz, transitions[1].0, 39_600, 36_000);
    }

    #[test]
    fn negative_and_over_24_hour_rule_times_are_applied() {
        let tz = parse_posix("STD0DST,J60/-2,300/26").expect("valid signed TZ rule");
        let transitions = tz.transitions_in(2024).expect("DST transitions");
        assert_eq!(transitions[0].0, seconds(2024, 2, 29, 22));
        assert_transition(&tz, transitions[0].0, 0, 3600);
        assert_eq!(transitions[1].0, seconds(2024, 10, 28, 1));
        assert_transition(&tz, transitions[1].0, 3600, 0);
    }

    #[test]
    fn footer_without_daylight_rules_stays_standard_time() {
        let bytes = tzif(b'2', &[], &[(0, 0, 0)], b"UTC\0", Some("UTC0"));
        let tz = super::super::tzif::Tzif::parse(&bytes).expect("valid standard-only TZif");
        for timestamp in [i64::MIN / 2, 0, i64::MAX / 2] {
            assert_eq!(tz.offset_info(timestamp).offset, 0);
            assert!(!tz.offset_info(timestamp).dst);
        }
    }

    #[test]
    fn malformed_posix_rules_are_rejected() {
        assert!(parse_posix("AAA25BBB,M1.1.0,M2.1.0").is_err());
        assert!(parse_posix("<A B>0").is_err());
    }
}
