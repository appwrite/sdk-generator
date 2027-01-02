//! `CoreExtension::convertDate()` and `formatDate()` on template values.

use super::datetime::DateTimeValue;
use super::zone::Zone;
use super::zone_value::ZoneValue;
use crate::error::Error;
use crate::runtime::Call;
use crate::value::{Value, php};
use std::borrow::Cow;
use std::sync::Arc;

pub(super) fn php_error(c: &Call<'_, '_>, message: &str) -> Error {
    c.error(format!(
        "An exception has been thrown during the rendering of a template (\"{message}\")."
    ))
}

fn parse_zone(c: &Call<'_, '_>, name: &str) -> Result<Zone, Error> {
    Zone::parse(name).map_err(|m| php_error(c, &m))
}

fn default_zone(c: &Call<'_, '_>) -> Result<Zone, Error> {
    let cfg = c.interp.environment().core_config();
    parse_zone(c, cfg.timezone.as_deref().unwrap_or(&cfg.default_timezone))
}

fn php_default_zone(c: &Call<'_, '_>) -> Result<Zone, Error> {
    parse_zone(c, &c.interp.environment().core_config().default_timezone)
}

/// The `$timezone` argument: `None` is `false` (leave unchanged).
fn target_zone(c: &Call<'_, '_>, tz: &Value) -> Result<Option<Zone>, Error> {
    match tz {
        Value::Bool(false) => Ok(None),
        Value::Null => default_zone(c).map(Some),
        Value::Object(o) => match o.as_any().downcast_ref::<ZoneValue>() {
            Some(z) => Ok(Some(z.zone().clone())),
            None => parse_zone(
                c,
                &php::to_php_string(&c.interp.environment_access(), tz).map_err(Error::from)?,
            )
            .map(Some),
        },
        other => {
            let name =
                php::to_php_string(&c.interp.environment_access(), other).map_err(Error::from)?;
            parse_zone(c, &name).map(Some)
        }
    }
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

pub(super) fn convert_date(
    c: &Call<'_, '_>,
    date: &Value,
    timezone: &Value,
) -> Result<DateTimeValue, Error> {
    let zone = target_zone(c, timezone)?;
    let now = (c.interp.environment().core_config().clock)();
    if let Value::Object(o) = date
        && let Some(d) = o.as_any().downcast_ref::<DateTimeValue>()
    {
        return Ok(match zone {
            Some(z) => d.with_zone(z),
            None => d.clone(),
        });
    }
    let make = |input: &str, zone: &Zone| {
        DateTimeValue::from_input(input, zone, now, false).map_err(|m| php_error(c, &m))
    };
    let fallback = || match &zone {
        Some(z) => Ok(z.clone()),
        None => default_zone(c),
    };
    let text = match date {
        Value::Null => return make("now", &fallback()?),
        Value::Array(_) => {
            return Err(php_error(
                c,
                "DateTime::__construct(): Argument #1 ($datetime) must be of type string, array given",
            ));
        }
        Value::Str(s) => Cow::Borrowed(s.as_ref()),
        Value::Float(f) if f.is_finite() => Cow::Owned(format!("@{f:.6}")),
        other => Cow::Owned(
            php::to_php_string(&c.interp.environment_access(), other).map_err(Error::from)?,
        ),
    };
    if text.as_ref() == "now" {
        return make("now", &fallback()?);
    }
    let text = text.as_ref();
    let parsed = if matches!(date, Value::Float(f) if f.is_finite()) {
        make(text, &Zone::utc())?
    } else if digits(text) || text.strip_prefix('-').is_some_and(digits) {
        make(&format!("@{text}"), &Zone::utc())?
    } else {
        make(text, &php_default_zone(c)?)?
    };
    Ok(match zone {
        Some(z) => parsed.with_zone(z),
        None => parsed,
    })
}

pub(super) fn object_value(d: DateTimeValue) -> Value {
    Value::Object(Arc::new(d))
}
