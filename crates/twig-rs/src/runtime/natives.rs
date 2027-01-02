//! Runtime implementations of filters, functions and tests, and the argument
//! binding that PHP derives from reflection (`CallableArgumentsExtractor`).

use super::Interp;
pub use super::builtin::Builtin;
use super::scope::Scope;
use crate::error::Error;
use crate::sync::MaybeSendSync;
use crate::value::{Array, Key, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// A declared parameter: required when `default` is `None`.
#[derive(Debug, Clone)]
pub struct Param {
    /// The parameter name, used for named arguments.
    pub name: &'static str,
    /// The default, or `None` for a required parameter.
    pub default: Option<Value>,
    /// The PHP reflection name, when it differs (`range()` is `start`/`end` in PHP but `low`/`high` in Twig).
    pub reflect: Option<&'static str>,
}

/// The parameter list of a native callable (the first parameter of a filter is its input).
#[derive(Debug, Clone, Default)]
pub struct Params {
    /// The parameters in declaration order.
    pub list: Vec<Param>,
    /// A trailing array receives the arbitrary and named extra arguments.
    pub variadic: bool,
}

impl Params {
    /// An empty parameter list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a required parameter.
    pub fn req(mut self, name: &'static str) -> Self {
        self.list.push(Param {
            name,
            default: None,
            reflect: None,
        });
        self
    }

    /// Sets the PHP reflection name of the last parameter.
    pub fn reflect_as(mut self, name: &'static str) -> Self {
        if let Some(p) = self.list.last_mut() {
            p.reflect = Some(name);
        }
        self
    }

    /// Adds an optional parameter with a default.
    pub fn opt(mut self, name: &'static str, default: impl Into<Value>) -> Self {
        self.list.push(Param {
            name,
            default: Some(default.into()),
            reflect: None,
        });
        self
    }

    /// Makes the last parameter collect the remaining arguments.
    pub fn variadic(mut self) -> Self {
        self.variadic = true;
        self
    }
}

/// What a native sees: the interpreter (output, environment, closures), the scope
/// (context variables) and the line of the call.
pub struct Call<'a, 'e> {
    /// The running interpreter.
    pub interp: &'a mut Interp<'e>,
    /// The template scope of the caller.
    pub scope: &'a mut Scope,
    /// The template line of the call.
    pub line: usize,
    /// The concrete name used in the template and the `*` wildcard captures.
    pub name: &'a str,
    /// The parts matched by `*` in a wildcard name.
    pub wildcards: &'a [String],
}

impl Call<'_, '_> {
    /// Calls an arrow function (or any closure value) with positional arguments.
    pub fn invoke(&mut self, f: &Value, args: Vec<Value>) -> Result<Value, Error> {
        self.interp.call_closure(f, args, self.line)
    }

    /// A runtime error located at the call.
    pub fn error(&self, message: impl Into<String>) -> Error {
        Error::runtime(message).at_line(self.line)
    }

    /// `needs_is_sandboxed`: whether the template runs under the sandbox.
    pub fn is_sandboxed(&self) -> bool {
        self.interp.is_sandboxed()
    }

    /// The environment charset.
    pub fn charset(&self) -> &str {
        &self.interp.env.options().charset
    }
}

#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
/// The signature of a native filter, function or test.
pub type NativeFn =
    Arc<dyn Fn(&mut Call<'_, '_>, Vec<Value>) -> Result<Value, Error> + Send + Sync>;

/// A native implementation (single-threaded wasm: no `Send + Sync` requirement).
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub type NativeFn = Arc<dyn Fn(&mut Call<'_, '_>, Vec<Value>) -> Result<Value, Error>>;

/// A native callable.
#[derive(Clone)]
pub struct Native {
    /// The declared parameters.
    pub params: Params,
    /// The implementation.
    pub run: NativeFn,
    /// Whether the interpreter may inline it.
    pub builtin: Builtin,
}

/// The registry of native implementations, keyed by registered (dynamic) name.
#[derive(Clone, Default)]
pub struct Natives {
    pub(crate) filters: HashMap<String, Arc<Native>>,
    pub(crate) functions: HashMap<String, Arc<Native>>,
    pub(crate) tests: HashMap<String, Arc<Native>>,
}

impl Natives {
    /// Registers the implementation of filter `name`.
    pub fn filter<F>(&mut self, name: &str, params: Params, f: F)
    where
        F: Fn(&mut Call<'_, '_>, Vec<Value>) -> Result<Value, Error> + MaybeSendSync + 'static,
    {
        self.filters.insert(
            name.to_owned(),
            Arc::new(Native {
                params,
                run: Arc::new(f),
                builtin: Builtin::None,
            }),
        );
    }

    /// Marks the filter `name` as the built-in `builtin` (see [`Builtin`]).
    pub fn tag_filter(&mut self, name: &str, builtin: Builtin) {
        if let Some(n) = self.filters.get_mut(name) {
            Arc::make_mut(n).builtin = builtin;
        }
    }

    /// Registers the implementation of function `name`.
    pub fn function<F>(&mut self, name: &str, params: Params, f: F)
    where
        F: Fn(&mut Call<'_, '_>, Vec<Value>) -> Result<Value, Error> + MaybeSendSync + 'static,
    {
        self.functions.insert(
            name.to_owned(),
            Arc::new(Native {
                params,
                run: Arc::new(f),
                builtin: Builtin::None,
            }),
        );
    }

    /// Registers the implementation of test `name`.
    pub fn test<F>(&mut self, name: &str, params: Params, f: F)
    where
        F: Fn(&mut Call<'_, '_>, Vec<Value>) -> Result<Value, Error> + MaybeSendSync + 'static,
    {
        self.tests.insert(
            name.to_owned(),
            Arc::new(Native {
                params,
                run: Arc::new(f),
                builtin: Builtin::None,
            }),
        );
    }

    /// The implementation of filter `name`.
    pub fn get_filter(&self, name: &str) -> Option<&Arc<Native>> {
        self.filters.get(name)
    }

    /// The implementation of function `name`.
    pub fn get_function(&self, name: &str) -> Option<&Arc<Native>> {
        self.functions.get(name)
    }

    /// The implementation of test `name`.
    pub fn get_test(&self, name: &str) -> Option<&Arc<Native>> {
        self.tests.get(name)
    }
}

/// An evaluated argument: positional or named.
pub enum Arg {
    /// A positional argument.
    Pos(Value),
    /// A named argument.
    Named(String, Value),
}
pub(crate) fn normalize(name: &str) -> String {
    name.replace('_', "").to_ascii_lowercase()
}

/// Validates call arguments before evaluation (`CallableArgumentsExtractor::extractArguments()`).
/// `keys`: argument node child keys; `leading`: implicit positionals such as a filter's input.
pub fn precheck(
    params: &Params,
    keys: &[&str],
    leading: usize,
    kind: &str,
    name: &str,
) -> Result<(), Box<(Error, Option<usize>)>> {
    let positional_key = |k: &str| !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit());
    let mut named: Vec<(String, usize)> = Vec::new();
    let mut explicit = 0;
    for (idx, k) in keys.iter().enumerate() {
        if positional_key(k) {
            if !named.is_empty() {
                return Err(Box::new((
                    Error::syntax(format!(
                        "Positional arguments cannot be used after named arguments for {kind} \"{name}\"."
                    )),
                    None,
                )));
            }
            explicit += 1;
        } else {
            named.push((normalize(k), idx));
        }
    }
    let skip = leading.min(params.list.len());
    let first_missing = |given: usize| params.list.get(skip + given);
    if named.is_empty() && !params.variadic {
        let required = params.list[skip..]
            .iter()
            .take_while(|p| p.default.is_none())
            .count();
        if explicit < required {
            let p = first_missing(explicit)
                .map(|p| p.reflect.unwrap_or(p.name))
                .unwrap_or("");
            return Err(Box::new((
                Error::syntax(format!(
                    "Value for argument \"{p}\" is required for {kind} \"{name}\"."
                )),
                None,
            )));
        }
        return Ok(());
    }
    let mut pos = 0;
    let mut used: Vec<usize> = Vec::new();
    for p in &params.list[skip..] {
        let norm = normalize(p.name);
        if let Some((_, idx)) = named.iter().find(|(n, _)| *n == norm) {
            if pos < explicit {
                return Err(Box::new((
                    Error::syntax(format!(
                        "Argument \"{}\" is defined twice for {kind} \"{name}\".",
                        p.name
                    )),
                    None,
                )));
            }
            used.push(*idx);
        } else if pos < explicit {
            pos += 1;
        } else if p.default.is_none() {
            return Err(Box::new((
                Error::syntax(format!(
                    "Value for argument \"{}\" is required for {kind} \"{name}\".",
                    p.name
                )),
                None,
            )));
        }
    }
    if !params.variadic {
        let unknown: Vec<&(String, usize)> =
            named.iter().filter(|(_, i)| !used.contains(i)).collect();
        if let Some((_, first_idx)) = unknown.first() {
            let all: Vec<&str> = params
                .list
                .iter()
                .skip(usize::from(kind == "filter"))
                .map(|p| p.name)
                .collect();
            let listed: Vec<&str> = unknown.iter().map(|(_, i)| keys[*i]).collect();
            return Err(Box::new((
                Error::syntax(format!(
                    "Unknown argument{} \"{}\" for {kind} \"{name}({})\".",
                    if unknown.len() > 1 { "s" } else { "" },
                    listed.join("\", \""),
                    all.join(", ")
                )),
                Some(*first_idx),
            )));
        }
    }
    Ok(())
}

/// Binds evaluated arguments to the declared parameters like
/// `CallableArgumentsExtractor::extractArguments()`. `kind` is `filter`, `function` or `test`.
pub fn bind(
    params: &Params,
    leading: Option<Value>,
    args: Vec<Arg>,
    kind: &str,
    name: &str,
) -> Result<Vec<Value>, Error> {
    let mut positional: Vec<Value> = leading.into_iter().collect();
    let mut named: Vec<(String, Value)> = Vec::new();
    for a in args {
        match a {
            Arg::Pos(v) => {
                if !named.is_empty() {
                    return Err(Error::syntax(format!(
                        "Positional arguments cannot be used after named arguments for {kind} \"{name}\"."
                    )));
                }
                positional.push(v);
            }
            Arg::Named(n, v) => named.push((n, v)),
        }
    }
    let n_params = params.list.len();
    let mut out: Vec<Option<Value>> = vec![None; n_params];
    let mut extra: Vec<Value> = Vec::new();
    for (i, v) in positional.into_iter().enumerate() {
        if i < n_params {
            out[i] = Some(v);
        } else {
            extra.push(v);
        }
    }
    let mut extra_named: Vec<(String, Value)> = Vec::new();
    for (n, v) in named {
        let norm = normalize(&n);
        match params.list.iter().position(|p| normalize(p.name) == norm) {
            Some(i) => {
                if out[i].is_some() {
                    return Err(Error::syntax(format!(
                        "Argument \"{}\" is defined twice for {kind} \"{name}\".",
                        params.list[i].name
                    )));
                }
                out[i] = Some(v);
            }
            None if params.variadic => extra_named.push((n, v)),
            None => {
                let names: Vec<&str> = params
                    .list
                    .iter()
                    .skip(usize::from(kind == "filter"))
                    .map(|p| p.name)
                    .collect();
                return Err(Error::syntax(format!(
                    "Unknown argument \"{n}\" for {kind} \"{name}({})\".",
                    names.join(", ")
                )));
            }
        }
    }
    let mut result = Vec::with_capacity(n_params + 1);
    for (i, slot) in out.into_iter().enumerate() {
        match slot {
            Some(v) => result.push(v),
            None => match &params.list[i].default {
                Some(d) => result.push(d.clone()),
                None => {
                    return Err(Error::syntax(format!(
                        "Value for argument \"{}\" is required for {kind} \"{name}\".",
                        params.list[i].name
                    )));
                }
            },
        }
    }
    if params.variadic {
        let mut arr = Array::from_list(extra);
        for (n, v) in extra_named {
            arr.insert(Key::from_str_normalized(&n), v);
        }
        result.push(Value::array(arr));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Params {
        Params::new().req("value").opt("by", 2)
    }

    #[test]
    fn binds_positional_defaults_and_named() {
        let r = bind(&params(), Some(Value::Int(1)), vec![], "filter", "f");
        assert_eq!(r.unwrap_or_default(), vec![Value::Int(1), Value::Int(2)]);
        let r = bind(
            &params(),
            Some(Value::Int(1)),
            vec![Arg::Named("by".into(), Value::Int(5))],
            "filter",
            "f",
        );
        assert_eq!(r.unwrap_or_default(), vec![Value::Int(1), Value::Int(5)]);
        let r = bind(
            &params(),
            Some(Value::Int(1)),
            vec![Arg::Pos(Value::Int(9)), Arg::Pos(Value::Int(8))],
            "filter",
            "f",
        );
        assert_eq!(r.unwrap_or_default().len(), 2);
    }

    #[test]
    fn reports_errors() {
        let e = |r: Result<Vec<Value>, Error>| r.err().map(|e| e.raw_message().to_owned());
        assert_eq!(
            e(bind(&params(), None, vec![], "filter", "f")).as_deref(),
            Some("Value for argument \"value\" is required for filter \"f\".")
        );
        assert_eq!(
            e(bind(
                &params(),
                Some(Value::Null),
                vec![Arg::Named("x".into(), Value::Null)],
                "filter",
                "f"
            ))
            .as_deref(),
            Some("Unknown argument \"x\" for filter \"f(by)\".")
        );
        assert_eq!(
            e(bind(
                &params(),
                Some(Value::Null),
                vec![Arg::Pos(Value::Null), Arg::Named("by".into(), Value::Null)],
                "filter",
                "f"
            ))
            .as_deref(),
            Some("Argument \"by\" is defined twice for filter \"f\".")
        );
        assert_eq!(
            e(bind(
                &params(),
                Some(Value::Null),
                vec![Arg::Named("by".into(), Value::Null), Arg::Pos(Value::Null)],
                "filter",
                "f"
            ))
            .as_deref(),
            Some("Positional arguments cannot be used after named arguments for filter \"f\".")
        );
    }

    #[test]
    fn variadic_collects_extras() {
        let p = Params::new().req("v").variadic();
        let r = bind(
            &p,
            Some(Value::Null),
            vec![
                Arg::Pos(Value::Int(1)),
                Arg::Named("k".into(), Value::Int(2)),
            ],
            "function",
            "f",
        )
        .unwrap_or_default();
        assert_eq!(r.len(), 2);
        assert_eq!(r[1].as_array().map(|a| a.len()), Some(2));
    }
}
