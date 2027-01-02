use super::convert::{convert_date, object_value};
use super::interval::IntervalValue;
use crate::error::Error;
use crate::runtime::{Call, Natives, Params};
use crate::value::Value;
use std::borrow::Cow;

fn date_format<'a>(
    c: &Call<'_, '_>,
    value: &Value,
    default: &'a str,
) -> Result<Cow<'a, str>, Error> {
    match value {
        Value::Null => Ok(Cow::Borrowed(default)),
        value => super::super::util::text(c, value).map(Cow::Owned),
    }
}

pub(in crate::ext::core) fn register(n: &mut Natives) {
    n.filter(
        "date",
        Params::new()
            .req("date")
            .opt("format", Value::Null)
            .opt("timezone", Value::Null),
        |c, a| {
            let cfg = c.interp.environment().core_config();
            if let Value::Object(o) = &a[0]
                && let Some(i) = o.as_any().downcast_ref::<IntervalValue>()
            {
                let format = date_format(c, &a[1], &cfg.interval_format)?;
                return Ok(Value::from(i.format(format.as_ref())));
            }
            let format = date_format(c, &a[1], &cfg.date_format)?;
            Ok(Value::from(
                convert_date(c, &a[0], &a[2])?.format(format.as_ref()),
            ))
        },
    );
    n.filter(
        "date_modify",
        Params::new().req("date").req("modifier"),
        |c, a| {
            let d = convert_date(c, &a[0], &Value::Bool(false))?;
            let modifier = super::super::util::text(c, &a[1])?;
            d.modified(&modifier)
                .map(object_value)
                .map_err(|m| super::convert::php_error(c, &m))
        },
    );
    n.function(
        "date",
        Params::new()
            .opt("date", Value::Null)
            .opt("timezone", Value::Null),
        |c, a| Ok(object_value(convert_date(c, &a[0], &a[1])?)),
    );
}
