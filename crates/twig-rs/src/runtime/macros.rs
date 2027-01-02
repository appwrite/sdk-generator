//! `Twig\TwigMacro::callLegacy()`: binding of macro call arguments.
//!
//! The planning is pure (no interpreter state): it maps the evaluated call arguments onto
//! the declared arguments and the variadic bucket, and reports the deprecations and errors
//! PHP Twig 3.31 raises for the cases that become errors in Twig 4.

use crate::ast::{Attr, Node, expr::RESERVED_NAME_PREFIX};
use crate::value::{Array, Key, Value};

/// One declared macro argument.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MacroArg {
    /// The name without the reserved prefix.
    pub name: String,
    /// The default value expression (constant).
    pub default: Node,
    /// Whether a default was written in the definition.
    pub has_default: bool,
}

/// The signature of a `MacroNode`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MacroSig {
    pub name: String,
    pub args: Vec<MacroArg>,
    /// `...name` variadic, if declared.
    pub variadic: Option<String>,
}

impl MacroSig {
    pub(crate) fn from_node(node: &Node) -> MacroSig {
        let name = node.name_attr().unwrap_or_default().to_owned();
        let variadic = match node.attr("variadic_name") {
            Some(Attr::Str(s)) => Some(s.clone()),
            _ => None,
        };
        let mut args = Vec::new();
        if let Some(arguments) = node.node("arguments") {
            for pair in arguments.children().chunks(2) {
                let [(_, key), (_, default)] = pair else {
                    continue;
                };
                let raw = key.name_attr().unwrap_or_default();
                args.push(MacroArg {
                    name: raw
                        .strip_prefix(RESERVED_NAME_PREFIX)
                        .unwrap_or(raw)
                        .to_owned(),
                    default: default.clone(),
                    has_default: !default.flag("is_implicit"),
                });
            }
        }
        MacroSig {
            name,
            args,
            variadic,
        }
    }

    /// The context key of the argument bucket (`varargs` for the legacy implicit one).
    pub(crate) fn bucket_name(&self) -> &str {
        self.variadic.as_deref().unwrap_or("varargs")
    }

    fn required_count(&self) -> usize {
        self.args
            .iter()
            .rposition(|a| !a.has_default)
            .map_or(0, |i| i + 1)
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.args.iter().position(|a| a.name == name)
    }
}

/// The outcome of binding call arguments: one entry per declared argument (`None` = use the
/// default) plus the bucket of extra arguments.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct CallPlan {
    pub values: Vec<Option<Value>>,
    pub bucket: Array,
    /// Messages of `trigger_deprecation('twig/twig', '3.29', ...)`, in order.
    pub deprecations: Vec<String>,
}

/// `callLegacy()`: `args` holds positional arguments under integer keys and named ones under
/// their name. `Err` is the message of a `RuntimeError`.
pub(crate) fn plan_call(
    sig: &MacroSig,
    args: &Array,
    source_name: &str,
    line: usize,
) -> Result<CallPlan, String> {
    // Fast path: positional arguments only, within the declared count and covering the
    // required ones; no error and no deprecation is possible.
    if args.len() <= sig.args.len()
        && args.len() >= sig.required_count()
        && args
            .keys()
            .enumerate()
            .all(|(i, k)| matches!(k, Key::Int(n) if *n == i as i64))
    {
        let mut values: Vec<Option<Value>> = Vec::with_capacity(sig.args.len());
        values.extend(args.values().map(|v| Some(v.clone())));
        values.resize(sig.args.len(), None);
        return Ok(CallPlan {
            values,
            ..CallPlan::default()
        });
    }
    let mut plan = CallPlan {
        values: vec![None; sig.args.len()],
        ..CallPlan::default()
    };
    let mut positional = 0usize;
    let mut saw_named = false;
    let mut misordered = false;
    let mut duplicate: Option<String> = None;
    for (key, _) in args.iter() {
        match key {
            Key::Int(_) => {
                misordered = misordered || saw_named;
                positional += 1;
            }
            Key::Str(name) => {
                saw_named = true;
                match sig.index_of(name) {
                    None => {}
                    Some(i) if duplicate.is_none() && i < positional => {
                        duplicate = Some(name.to_string());
                    }
                    Some(_) => {}
                }
            }
        }
    }
    if misordered {
        return Err(format!(
            "Positional arguments cannot be used after named arguments for macro \"{}\".",
            sig.name
        ));
    }
    if let Some(d) = duplicate {
        return Err(format!(
            "Argument \"{d}\" is defined twice for macro \"{}\".",
            sig.name
        ));
    }
    legacy_deprecations(sig, args, positional, source_name, line, &mut plan);
    let mut seen_positional = 0usize;
    for (key, value) in args.iter() {
        match key {
            Key::Int(_) => {
                match plan.values.get_mut(seen_positional) {
                    Some(slot) => *slot = Some(value.clone()),
                    None => plan.bucket.push(value.clone()),
                }
                seen_positional += 1;
            }
            Key::Str(name) => match sig.index_of(name) {
                Some(i) => plan.values[i] = Some(value.clone()),
                None => plan.bucket.insert(Key::Str(name.clone()), value.clone()),
            },
        }
    }
    Ok(plan)
}

/// `triggerLegacyDeprecations()`.
fn legacy_deprecations(
    sig: &MacroSig,
    args: &Array,
    positional: usize,
    source_name: &str,
    line: usize,
    plan: &mut CallPlan,
) {
    let place = || format!("(in \"{source_name}\" at line {line})");
    if positional < sig.required_count() {
        for (i, a) in sig.args.iter().enumerate() {
            if a.has_default || i < positional || args.get_str(&a.name).is_some() {
                continue;
            }
            plan.deprecations.push(format!(
                "Not passing a value for the \"{}\" argument of macro \"{}\" is deprecated and the argument will be required in Twig 4.0; give it a default value in the macro definition or pass a value when calling it {}.",
                a.name,
                sig.name,
                place()
            ));
        }
    }
    if sig.variadic.is_some() {
        return;
    }
    if positional > sig.args.len() {
        plan.deprecations.push(format!(
            "Passing more arguments than the macro \"{}\" accepts is deprecated and will throw in Twig 4.0; declare a variadic argument (\"...name\") in the macro definition to accept extra arguments {}.",
            sig.name,
            place()
        ));
    }
    for (key, _) in args.iter() {
        if let Key::Str(name) = key
            && sig.index_of(name).is_none()
        {
            plan.deprecations.push(format!(
                "Passing the unknown named argument \"{name}\" to the macro \"{}\" is deprecated and will throw in Twig 4.0; declare a variadic argument (\"...name\") in the macro definition to accept it {}.",
                sig.name,
                place()
            ));
        }
    }
}

#[cfg(test)]
mod tests;
