use super::super::util::text;
use crate::error::Error;
use crate::runtime::{Call, Natives, Params};
use crate::value::{Array, Value};

fn lookup(
    c: &Call<'_, '_>,
    class: &Value,
) -> Result<Option<std::sync::Arc<super::EnumDef>>, Error> {
    let name = text(c, class)?;
    Ok(c.interp
        .environment()
        .core_config()
        .enums
        .get(name.trim_start_matches('\\'))
        .cloned())
}

pub(in crate::ext::core) fn register(n: &mut Natives) {
    n.function(
        "enum_cases",
        Params::new().req("enum"),
        |c, a| match lookup(c, &a[0])? {
            Some(def) => Ok(Value::array(Array::from_list(def.cases()))),
            None => Err(c.error(format!("Enum \"{}\" does not exist.", text(c, &a[0])?))),
        },
    );
    n.function("enum", Params::new().req("enum"), |c, a| {
        let name = text(c, &a[0])?;
        let Some(def) = lookup(c, &a[0])? else {
            return Err(c.error(format!("\"{name}\" is not an enum.")));
        };
        def.cases()
            .into_iter()
            .next()
            .ok_or_else(|| c.error(format!("\"{name}\" is an empty enum.")))
    });
}
