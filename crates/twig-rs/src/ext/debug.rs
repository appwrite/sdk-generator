//! `Twig\Extension\DebugExtension`: the `dump()` function.

use crate::env::{Extension, Function};
use crate::runtime::{Natives, Params};
use crate::value::{Array, Key, Value, php};

#[derive(Debug, Default, Clone)]
/// `Twig\Extension\DebugExtension`: adds `dump()` (PHP `var_dump` format, only in debug mode).
pub struct DebugExtension;

impl Extension for DebugExtension {
    fn name(&self) -> &str {
        "Twig\\Extension\\DebugExtension"
    }

    fn functions(&self) -> Vec<Function> {
        // `dump()` output is HTML-safe when PHP runs under the CLI SAPI (the oracle does).
        vec![
            Function::new("dump")
                .needs_context()
                .needs_environment()
                .variadic()
                .is_safe(&["html"]),
        ]
    }

    fn register_natives(&self, natives: &mut Natives) {
        natives.function("dump", Params::new().variadic(), |c, a| {
            if !c.interp.environment().options().debug {
                return Ok(Value::Null);
            }
            let vars = match a.first() {
                Some(Value::Array(extra)) if !extra.is_empty() => {
                    extra.values().cloned().collect::<Vec<_>>()
                }
                _ => {
                    let mut all = Array::new();
                    for (k, v) in c.scope.ctx.iter() {
                        all.insert(k.clone(), v.clone());
                    }
                    vec![Value::array(all)]
                }
            };
            let mut out = String::new();
            for v in &vars {
                var_dump(v, 0, &mut out);
            }
            Ok(Value::from(out))
        });
    }
}

/// `var_dump()` as printed by PHP without xdebug.
pub(crate) fn var_dump(v: &Value, depth: usize, out: &mut String) {
    let pad = " ".repeat(depth);
    match v {
        Value::Null => out.push_str(&format!("{pad}NULL\n")),
        Value::Bool(b) => out.push_str(&format!("{pad}bool({b})\n")),
        Value::Int(i) => out.push_str(&format!("{pad}int({i})\n")),
        Value::Float(f) => out.push_str(&format!("{pad}float({})\n", php::float_repr(*f, false))),
        Value::Str(s) => out.push_str(&format!("{pad}string({}) \"{s}\"\n", s.len())),
        Value::Array(a) => {
            out.push_str(&format!("{pad}array({}) {{\n", a.len()));
            for (k, item) in a.iter() {
                match k {
                    Key::Int(i) => out.push_str(&format!("{pad}  [{i}]=>\n")),
                    Key::Str(s) => out.push_str(&format!("{pad}  [\"{s}\"]=>\n")),
                }
                var_dump(item, depth + 2, out);
            }
            out.push_str(&format!("{pad}}}\n"));
        }
        Value::Markup(_) => out.push_str(&format!("{pad}object(Twig\\Markup)#1 (0) {{\n{pad}}}\n")),
        Value::Object(o) => out.push_str(&format!(
            "{pad}object({})#1 (0) {{\n{pad}}}\n",
            o.type_name()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_dump() {
        let ext = DebugExtension;
        let functions = ext.functions();
        assert_eq!(functions.len(), 1);
        let dump = &functions[0];
        assert_eq!(dump.name(), "dump");
        assert!(dump.requires_context() && dump.requires_environment() && dump.is_variadic());
        assert_eq!(
            dump.options().is_safe.as_deref(),
            Some(&["html".to_owned()][..])
        );
        assert_eq!(ext.name(), "Twig\\Extension\\DebugExtension");
    }

    #[test]
    fn var_dump_formats_like_php() {
        let mut arr = Array::new();
        arr.insert(Key::from_str_normalized("a"), Value::Int(1));
        arr.insert(Key::Int(5), Value::Float(1.0));
        let mut out = String::new();
        for v in [
            Value::Null,
            Value::Bool(true),
            Value::str("b"),
            Value::array(arr),
        ] {
            var_dump(&v, 0, &mut out);
        }
        assert_eq!(
            out,
            "NULL\nbool(true)\nstring(1) \"b\"\narray(2) {\n  [\"a\"]=>\n  int(1)\n  [5]=>\n  float(1)\n}\n"
        );
    }
}
