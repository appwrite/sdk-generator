//! The `date` and `date_modify` filters, the `date()` function and the DateTime, DateTimeZone
//! and DateInterval host values (feature `date`, using system, environment-owned or thread-default TZif data).
//! `strtotime()` is only implemented for the subset documented in [`parse`].

pub mod civil;
mod convert;
pub mod datetime;
mod diff;
pub mod format;
pub mod interval;
mod natives;
pub mod parse;
mod posix;
pub mod relative;
mod tzdata;
mod tzif;
#[cfg(test)]
mod tzif_test_support;
pub mod zone;
pub mod zone_value;

pub use datetime::DateTimeValue;
pub use interval::IntervalValue;
pub(crate) use tzdata::{ActiveTimezoneGuard, TimezoneDatabase};
pub use tzdata::{TzProvider, set_tz_provider};
pub use zone::Zone;
pub use zone_value::ZoneValue;

pub(super) use natives::register;

/// Checks a timezone name for `Environment::set_timezone()`.
pub(crate) fn validate_timezone(name: &str) -> Result<(), String> {
    Zone::parse(name).map(|_| ())
}
