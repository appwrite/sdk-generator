//! Per-node data derived once from the generic tree and cached on the node
//! ([`crate::ast::NodeCache`]): constants as values, interned variable keys, resolved
//! callables. It only precomputes what the generic path would recompute on every visit.

use super::call_plan::CallPlan;
use crate::ast::{Attr, Node, NodeKind as K};
use crate::env::Environment;
use crate::runtime::closure::ArrowDef;
use crate::runtime::macros::MacroSig;
use crate::runtime::{Builtin, Native};
use crate::value::{Key, Value};
use std::hash::BuildHasher;
use std::sync::Arc;

/// The special variable names of `NameExpression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NameKind {
    Plain,
    SelfName,
    Context,
    Charset,
}

/// What the interpreter derives from a node on first visit.
pub(crate) struct Meta {
    /// `_defined_test`: the node is compiled for the `defined` test.
    pub defined_test: bool,
    pub op: Lowered,
}

pub(crate) enum Lowered {
    /// Nothing precomputed: take the generic path.
    Plain,
    Const(Value),
    Name {
        key: Key,
        kind: NameKind,
        always_defined: bool,
        ignore: bool,
    },
    Print(PrintPlan),
    Attr(AttrInfo),
    /// A filter, function or test call.
    Call(CallInfo),
    For(ForInfo),
    Arrow(Arc<ArrowDef>),
    /// `MacroNode`: the signature and argument keys.
    Macro(MacroDef),
    MacroRef(MacroRefInfo),
    /// `SetNode` assigning a single context variable.
    Set(SetInfo),
    /// `ArrayExpression` made only of constants: evaluated once, shared afterwards.
    ConstArray(std::sync::OnceLock<Value>),
}

/// `{% set name = value %}` for one context variable.
pub(crate) struct SetInfo {
    pub key: Key,
    pub capture: bool,
    pub safe: bool,
}

/// Whether an `ArrayExpression` is built from constants only (nested literals included).
fn is_const_array(node: &Node) -> bool {
    let items = node.children();
    items.len().is_multiple_of(2)
        && items.chunks(2).all(|pair| {
            let [(_, key), (_, value)] = pair else {
                return false;
            };
            matches!(
                key.kind(),
                K::ConstantExpression | K::LocalVariable | K::MacroVariable
            ) && match value.kind() {
                K::ConstantExpression => true,
                K::ArrayExpression => is_const_array(value),
                _ => false,
            }
        })
}

/// A macro definition prepared for calls.
pub(crate) struct MacroDef {
    pub sig: MacroSig,
    pub keys: Vec<Key>,
    pub bucket_key: Key,
    /// The size of the last output, to size the next capture buffer.
    pub hint: std::sync::atomic::AtomicUsize,
}

/// A macro call site: the namespace variable and the macro name when both are static.
pub(crate) struct MacroRefInfo {
    pub ns_name: String,
    pub name: Option<String>,
}

/// The loop variables of a `for` tag, interned once.
pub(crate) struct ForInfo {
    pub key_name: String,
    pub val_name: String,
    pub loop_key: Key,
    pub key_key: Key,
    pub val_key: Key,
    /// Nothing in the loop can observe the context bookkeeping (see `loop_scan`).
    pub simple: bool,
    /// Bitset of observed `loop` fields; bit 7 marks any property access.
    pub loop_fields: u8,
}

/// A resolved native call. `fast` is set when the arguments are all positional and statically
/// valid, so the call needs no argument binding beyond filling in defaults.
pub(crate) struct CallInfo {
    pub native: Option<Arc<Native>>,
    pub name: String,
    pub wildcards: Vec<String>,
    pub fast: bool,
    pub plan: Option<CallPlan>,
}

/// A `GetAttrExpression` with its flags and, for a constant attribute, the array key.
pub(crate) struct AttrInfo {
    pub ignore: bool,
    pub null_safe: bool,
    /// The `type` attribute: `any`, `array` or `method`.
    pub call: String,
    /// The attribute is a constant: its value and the array key it maps to.
    pub item: Option<(Value, Option<Key>)>,
    /// The hash of `item`'s normalized array key under `FoldState`.
    pub item_hash: Option<u64>,
    /// The call has arguments (otherwise the argument node is skipped).
    pub has_args: bool,
}

/// How a `{{ ... }}` prints.
pub(crate) struct PrintPlan {
    /// The expression is the automatic (or explicit) `escape` filter with constant arguments:
    /// the value can be escaped straight into the output.
    pub escape: Option<EscapeCfg>,
}

/// The constant arguments of an inlined `escape` filter call.
pub(crate) struct EscapeCfg {
    pub strategy: String,
    pub auto: bool,
    /// The strategy as a template value (for the generic fallback).
    pub strategy_value: Value,
    pub html: bool,
    /// One of the built-in strategies (values other than strings print unescaped).
    pub builtin: bool,
}

thread_local! {
    /// The meta of nodes that cannot be cached (leaked once per thread).
    static PLAIN: &'static Meta = Box::leak(Box::new(Meta {
        defined_test: false,
        op: Lowered::Plain,
    }));
}

pub(crate) fn meta<'n>(node: &'n Node, env: &Environment) -> &'n Meta {
    node.cache()
        .get_or_init(|| build(node, env))
        .unwrap_or_else(|| PLAIN.with(|p| *p))
}

fn escape_cfg(expr: &Node, env: &Environment) -> Option<EscapeCfg> {
    if expr.kind() != K::EscapeFilter {
        return None;
    }
    let Some(Attr::Filter(f)) = expr.attr("twig_callable") else {
        return None;
    };
    let native = env.natives().get_filter(f.dynamic_name())?;
    if native.builtin != Builtin::Escape {
        return None;
    }
    let args = expr.node("arguments")?;
    let konst = |i: usize| -> Option<&Attr> {
        let (k, n) = args.children().get(i)?;
        (*k == i.to_string() && n.kind() == K::ConstantExpression)
            .then(|| n.attr("value"))
            .flatten()
    };
    let strategy = konst(0)?.as_str()?.to_owned();
    if args.len() != 3 || !matches!(konst(1)?, Attr::Null) {
        return None;
    }
    let Attr::Bool(auto) = konst(2)? else {
        return None;
    };
    Some(EscapeCfg {
        html: strategy == "html",
        builtin: crate::escaper::BUILTIN_STRATEGIES.contains(&strategy.as_str()),
        strategy_value: Value::str(&strategy),
        strategy,
        auto: *auto,
    })
}

fn call_info(node: &Node, env: &Environment) -> Lowered {
    let (native, name, wildcards, leading, kind) = match node.attr("twig_callable") {
        Some(Attr::Filter(f)) => (
            env.natives().get_filter(f.dynamic_name()),
            f.name(),
            f.arguments(),
            1,
            "filter",
        ),
        Some(Attr::Function(f)) => (
            env.natives().get_function(f.dynamic_name()),
            f.name(),
            f.arguments(),
            0,
            "function",
        ),
        Some(Attr::Test(t)) => (
            env.natives().get_test(t.dynamic_name()),
            t.name(),
            t.arguments(),
            1,
            "test",
        ),
        _ => return Lowered::Plain,
    };
    let arguments = node.node("arguments");
    let positional_only = arguments.is_none_or(|a| {
        a.children().iter().all(|(k, n)| {
            !k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()) && n.kind() != K::SpreadUnary
        })
    });
    let fast = positional_only
        && native.is_some_and(|nat| {
            let given = arguments.map_or(0, Node::len);
            let skip = leading.min(nat.params.list.len());
            let required = nat.params.list[skip..]
                .iter()
                .take_while(|p| p.default.is_none())
                .count();
            !nat.params.variadic && given >= required
        });
    let plan = native.and_then(|nat| {
        if arguments.is_some_and(|a| a.children().iter().any(|(_, n)| n.kind() == K::SpreadUnary)) {
            return None;
        }
        let keys: Vec<&str> = arguments
            .into_iter()
            .flat_map(|args| args.children().iter().map(|(key, _)| key.as_str()))
            .collect();
        Some(CallPlan::new(&nat.params, &keys, leading, kind, name))
    });
    Lowered::Call(CallInfo {
        native: native.cloned(),
        name: name.to_owned(),
        wildcards: wildcards.to_vec(),
        fast,
        plan,
    })
}

fn build(node: &Node, env: &Environment) -> Meta {
    let op = match node.kind() {
        K::ConstantExpression => {
            Lowered::Const(node.attr("value").map_or(Value::Null, const_value))
        }
        K::ContextVariable => {
            let name = node.name_attr().unwrap_or_default();
            Lowered::Name {
                key: Key::from_str_normalized(name),
                kind: match name {
                    "_self" => NameKind::SelfName,
                    "_context" => NameKind::Context,
                    "_charset" => NameKind::Charset,
                    _ => NameKind::Plain,
                },
                always_defined: node.flag("always_defined"),
                ignore: node.flag("ignore_strict_check"),
            }
        }
        K::GetAttrExpression => {
            let item = node
                .node("attribute")
                .filter(|a| a.kind() == K::ConstantExpression)
                .and_then(|a| a.attr("value"))
                .map(|a| {
                    let v = const_value(a);
                    // `getAttribute()` maps bool/float items to integers for array access.
                    let arr = match &v {
                        Value::Bool(b) => Value::Int(i64::from(*b)),
                        Value::Float(f) => Value::Int(crate::value::php::float_to_int(*f)),
                        other => other.clone(),
                    };
                    (v, Key::from_value(&arr))
                });
            let item_hash = item
                .as_ref()
                .and_then(|(_, key)| key.as_ref())
                .map(|key| crate::hash::FoldState::default().hash_one(key));
            Lowered::Attr(AttrInfo {
                ignore: node.flag("ignore_strict_check"),
                null_safe: node.flag("null_safe"),
                call: node
                    .attr("type")
                    .and_then(Attr::as_str)
                    .unwrap_or("any")
                    .to_owned(),
                item,
                item_hash,
                has_args: node
                    .node("arguments")
                    .is_some_and(|a| a.kind() != K::ArrayExpression || !a.is_empty()),
            })
        }
        k if k.is_filter() || k.is_function() || k.is_test() => call_info(node, env),
        K::ForNode => {
            let name = |n: &str| {
                node.node(n)
                    .and_then(Node::name_attr)
                    .unwrap_or_default()
                    .to_owned()
            };
            let (key_name, val_name) = (name("key_target"), name("value_target"));
            let simple = !super::loop_scan::observes_context(node);
            let loop_fields = if simple {
                super::loop_scan::used_loop_fields(node)
            } else {
                0
            };
            Lowered::For(ForInfo {
                loop_key: Key::from_str_normalized("loop"),
                key_key: Key::from_str_normalized(&key_name),
                val_key: Key::from_str_normalized(&val_name),
                key_name,
                val_name,
                simple,
                loop_fields,
            })
        }
        K::ArrowFunctionExpression => match (node.node("expr"), node.node("names")) {
            (Some(expr), Some(names)) => Lowered::Arrow(Arc::new(ArrowDef {
                keys: names
                    .children()
                    .iter()
                    .map(|(_, n)| Key::from_str_normalized(n.name_attr().unwrap_or_default()))
                    .collect(),
                expr: expr.clone(),
            })),
            _ => Lowered::Plain,
        },
        K::MacroNode => {
            let sig = MacroSig::from_node(node);
            Lowered::Macro(MacroDef {
                keys: sig
                    .args
                    .iter()
                    .map(|a| Key::from_str_normalized(&a.name))
                    .collect(),
                bucket_key: Key::from_str_normalized(sig.bucket_name()),
                hint: std::sync::atomic::AtomicUsize::new(0),
                sig,
            })
        }
        K::MacroReferenceExpression => match node.node("template") {
            Some(var) => Lowered::MacroRef(MacroRefInfo {
                ns_name: macro_var_name(var),
                name: match node.node("name") {
                    None => Some(node.name_attr().unwrap_or_default().to_owned()),
                    Some(_) => None,
                },
            }),
            None => Lowered::Plain,
        },
        K::SetNode => match node.node("names") {
            Some(names) => {
                let single = if names.kind() == K::Nodes {
                    match names.children() {
                        [(_, only)] => Some(only),
                        _ => None,
                    }
                } else {
                    Some(names)
                };
                match single {
                    Some(t) if !matches!(t.kind(), K::LocalVariable | K::MacroVariable) => {
                        Lowered::Set(SetInfo {
                            key: Key::from_str_normalized(t.name_attr().unwrap_or_default()),
                            capture: node.flag("capture"),
                            safe: node.flag("safe"),
                        })
                    }
                    _ => Lowered::Plain,
                }
            }
            None => Lowered::Plain,
        },
        K::ArrayExpression if is_const_array(node) => {
            Lowered::ConstArray(std::sync::OnceLock::new())
        }
        K::PrintNode => Lowered::Print(PrintPlan {
            escape: node.node("expr").and_then(|e| escape_cfg(e, env)),
        }),
        _ => Lowered::Plain,
    };
    Meta {
        defined_test: node.flag("_defined_test"),
        op,
    }
}

pub(crate) fn macro_var_name(var: &Node) -> String {
    match var.attr("name") {
        Some(Attr::Str(s)) => s.clone(),
        Some(Attr::Int(i)) => i.to_string(),
        _ => match var.attr("_ns") {
            Some(Attr::Str(s)) => s.clone(),
            _ => String::new(),
        },
    }
}

pub(crate) fn const_value(a: &Attr) -> Value {
    match a {
        Attr::Bool(b) => Value::Bool(*b),
        Attr::Int(i) => Value::Int(*i),
        Attr::Float(f) => Value::Float(*f),
        Attr::Str(s) => Value::str(s),
        _ => Value::Null,
    }
}
