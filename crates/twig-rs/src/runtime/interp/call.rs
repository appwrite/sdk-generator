//! Filter, function and test calls.

use super::Interp;
use super::call_plan::{ArgBinding, CallPlan};
use super::lower::{self, CallInfo, Lowered};
use crate::ast::{Attr, Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::natives::{Arg, Call, Native, bind, precheck};
use crate::runtime::scope::Scope;
use crate::value::{Array, Key, Value};

fn is_positional(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit())
}

impl Interp<'_> {
    pub(crate) fn eval_args(
        &mut self,
        args: Option<&Node>,
        scope: &mut Scope,
    ) -> Result<Vec<Arg>, Error> {
        let mut out = Vec::new();
        let Some(args) = args else { return Ok(out) };
        for (key, n) in args.children() {
            if n.kind() == K::SpreadUnary {
                let inner = match n.node("node") {
                    Some(i) => self.eval(i, scope)?,
                    None => Value::Null,
                };
                let iterable = match &inner {
                    Value::Array(_) => true,
                    Value::Object(o) => self.access().iterate(&**o).is_some(),
                    _ => false,
                };
                if !iterable {
                    return Err(self.runtime_error(
                        scope,
                        format!(
                            "An exception has been thrown during the rendering of a template (\"Only arrays and Traversables can be unpacked, {} given\").",
                            inner.type_name()
                        ),
                        n.line(),
                    ));
                }
                for (k, v) in self.iterable_pairs(&inner) {
                    match k {
                        Value::Str(s) => out.push(Arg::Named(s.to_string(), v)),
                        _ => out.push(Arg::Pos(v)),
                    }
                }
                continue;
            }
            let v = self.eval(n, scope)?;
            if is_positional(key) {
                out.push(Arg::Pos(v));
            } else {
                out.push(Arg::Named(key.clone(), v));
            }
        }
        Ok(out)
    }

    fn eval_planned_args(
        &mut self,
        plan: &CallPlan,
        native: &Native,
        leading: Option<Value>,
        args: Option<&Node>,
        scope: &mut Scope,
    ) -> Result<Vec<Value>, Error> {
        let n_params = native.params.list.len();
        let mut bound = Vec::with_capacity(n_params + usize::from(native.params.variadic));
        bound.extend(
            native
                .params
                .list
                .iter()
                .map(|param| param.default.clone().unwrap_or(Value::Null)),
        );
        let mut extra_pos = Vec::new();
        if let Some(value) = leading {
            if n_params > 0 {
                bound[0] = value;
            } else if plan.leading_extra {
                extra_pos.push(value);
            }
        }
        let mut extra_named = Vec::new();
        if let Some(args) = args {
            for ((key, node), binding) in args.children().iter().zip(&plan.bindings) {
                let value = self.eval(node, scope)?;
                match binding {
                    ArgBinding::Slot(index) => bound[*index] = value,
                    ArgBinding::ExtraPosition => extra_pos.push(value),
                    ArgBinding::ExtraNamed => extra_named.push((key.as_str(), value)),
                    ArgBinding::Ignore => {}
                }
            }
        }
        if native.params.variadic {
            let mut extra = Array::from_list(extra_pos);
            for (name, value) in extra_named {
                extra.insert(Key::from_str_normalized(name), value);
            }
            bound.push(Value::array(extra));
        }
        Ok(bound)
    }

    fn precheck_plan(&self, plan: &CallPlan, node: &Node, scope: &Scope) -> Result<(), Error> {
        let Some((error, idx)) = &plan.precheck_error else {
            return Ok(());
        };
        let line = idx
            .and_then(|i| {
                node.node("arguments")?
                    .children()
                    .get(i)
                    .map(|(_, node)| node.line())
            })
            .unwrap_or_else(|| node.line());
        Err(error.clone().at_line(line).in_source(&scope.tpl.source))
    }

    /// Validates named arguments before evaluating any argument expression.
    fn precheck_args(
        &self,
        native: &Native,
        node: &Node,
        leading: usize,
        kind: &str,
        name: &str,
        scope: &Scope,
    ) -> Result<(), Error> {
        let positional_only = node.node("arguments").is_none_or(|a| {
            a.children()
                .iter()
                .all(|(k, n)| is_positional(k) && n.kind() != K::SpreadUnary)
        });
        if positional_only && !native.params.variadic {
            // Only the "required argument missing" check can fail without named arguments.
            let given = node.node("arguments").map_or(0, Node::len);
            let skip = leading.min(native.params.list.len());
            let required = native.params.list[skip..]
                .iter()
                .take_while(|p| p.default.is_none())
                .count();
            if given >= required {
                return Ok(());
            }
        }
        let keys: Vec<&str> = node
            .node("arguments")
            .map(|a| a.children().iter().map(|(k, _)| k.as_str()).collect())
            .unwrap_or_default();
        precheck(&native.params, &keys, leading, kind, name).map_err(|boxed| {
            let (e, idx) = *boxed;
            let line = idx
                .and_then(|i| {
                    node.node("arguments")?
                        .children()
                        .get(i)
                        .map(|(_, n)| n.line())
                })
                .unwrap_or_else(|| node.line());
            e.at_line(line).in_source(&scope.tpl.source)
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn run_native(
        &mut self,
        native: &Native,
        leading: Option<Value>,
        args: Vec<Arg>,
        kind: &str,
        name: &str,
        wildcards: &[String],
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let bound = bind(&native.params, leading, args, kind, name)
            .map_err(|e| e.at_line(node.line()).in_source(&scope.tpl.source))?;
        self.run_native_bound(native, bound, name, wildcards, node, scope)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_native_bound(
        &mut self,
        native: &Native,
        bound: Vec<Value>,
        name: &str,
        wildcards: &[String],
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        self.line = node.line();
        let line = node.line();
        let mut call = Call {
            interp: self,
            scope,
            line,
            name,
            wildcards,
        };
        let r = (native.run)(&mut call, bound);
        r.map_err(|e| self.locate(e, scope, line))
    }

    /// A call whose arguments are positional and statically valid (see `CallInfo::fast`):
    /// the bound argument list is the input, the argument values and the parameter defaults.
    fn run_fast(
        &mut self,
        info: &CallInfo,
        native: &Native,
        input: Option<Value>,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let n_params = native.params.list.len();
        let mut bound: Vec<Value> = Vec::with_capacity(n_params);
        bound.extend(input);
        bound.truncate(n_params);
        if let Some(args) = node.node("arguments") {
            for (_, n) in args.children() {
                let v = self.eval(n, scope)?;
                if bound.len() < n_params {
                    bound.push(v);
                }
            }
        }
        for p in &native.params.list[bound.len()..] {
            bound.push(p.default.clone().unwrap_or(Value::Null));
        }
        let line = node.line();
        self.line = line;
        let mut call = Call {
            interp: self,
            scope,
            line,
            name: &info.name,
            wildcards: &info.wildcards,
        };
        let r = (native.run)(&mut call, bound);
        r.map_err(|e| self.locate(e, scope, line))
    }

    pub(crate) fn eval_filter(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let info = match &lower::meta(node, self.env).op {
            Lowered::Call(info) => Some(info),
            _ => None,
        };
        if let Some(info) = info {
            if info.fast
                && let Some(native) = &info.native
            {
                let input = match node.node("node") {
                    Some(n) => self.eval(n, scope)?,
                    None => Value::Null,
                };
                return self.run_fast(info, native, Some(input), node, scope);
            }
            if let (Some(native), Some(plan)) = (&info.native, &info.plan) {
                self.precheck_plan(plan, node, scope)?;
                if plan.valid {
                    let input = match node.node("node") {
                        Some(n) => self.eval(n, scope)?,
                        None => Value::Null,
                    };
                    let bound = self.eval_planned_args(
                        plan,
                        native,
                        Some(input),
                        node.node("arguments"),
                        scope,
                    )?;
                    return self.run_native_bound(
                        native,
                        bound,
                        &info.name,
                        &info.wildcards,
                        node,
                        scope,
                    );
                }
            }
        }
        let Some(Attr::Filter(filter)) = node.attr("twig_callable") else {
            return Err(Error::not_implemented("filter without callable"));
        };
        let filter = filter.clone();
        let Some(native) = self
            .env
            .natives()
            .get_filter(filter.dynamic_name())
            .cloned()
        else {
            return Err(Error::not_implemented(super::feature_hint::missing_native(
                "filter",
                filter.dynamic_name(),
            )));
        };
        self.precheck_args(&native, node, 1, "filter", filter.name(), scope)?;
        let input = match node.node("node") {
            Some(n) => self.eval(n, scope)?,
            None => Value::Null,
        };
        let args = self.eval_args(node.node("arguments"), scope)?;
        self.run_native(
            &native,
            Some(input),
            args,
            "filter",
            filter.name(),
            filter.arguments(),
            node,
            scope,
        )
    }

    pub(crate) fn eval_function(&mut self, node: &Node, scope: &mut Scope) -> Result<Value, Error> {
        let info = match &lower::meta(node, self.env).op {
            Lowered::Call(info) => Some(info),
            _ => None,
        };
        if let Some(info) = info {
            if info.fast
                && let Some(native) = &info.native
            {
                return self.run_fast(info, native, None, node, scope);
            }
            if let (Some(native), Some(plan)) = (&info.native, &info.plan) {
                self.precheck_plan(plan, node, scope)?;
                if plan.valid {
                    let bound =
                        self.eval_planned_args(plan, native, None, node.node("arguments"), scope)?;
                    return self.run_native_bound(
                        native,
                        bound,
                        &info.name,
                        &info.wildcards,
                        node,
                        scope,
                    );
                }
            }
        }
        let Some(Attr::Function(function)) = node.attr("twig_callable") else {
            return Err(Error::not_implemented("function without callable"));
        };
        let function = function.clone();
        let Some(native) = self
            .env
            .natives()
            .get_function(function.dynamic_name())
            .cloned()
        else {
            return Err(Error::not_implemented(super::feature_hint::missing_native(
                "function",
                function.dynamic_name(),
            )));
        };
        self.precheck_args(&native, node, 0, "function", function.name(), scope)?;
        let args = self.eval_args(node.node("arguments"), scope)?;
        self.run_native(
            &native,
            None,
            args,
            "function",
            function.name(),
            function.arguments(),
            node,
            scope,
        )
    }

    pub(crate) fn call_test_node(
        &mut self,
        node: &Node,
        input: Value,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let info = match &lower::meta(node, self.env).op {
            Lowered::Call(info) => Some(info),
            _ => None,
        };
        if let Some(info) = info {
            if info.fast
                && let Some(native) = &info.native
            {
                return self.run_fast(info, native, Some(input), node, scope);
            }
            if let (Some(native), Some(plan)) = (&info.native, &info.plan)
                && plan.valid
            {
                let bound = self.eval_planned_args(
                    plan,
                    native,
                    Some(input),
                    node.node("arguments"),
                    scope,
                )?;
                return self.run_native_bound(
                    native,
                    bound,
                    &info.name,
                    &info.wildcards,
                    node,
                    scope,
                );
            }
        }
        let Some(Attr::Test(test)) = node.attr("twig_callable") else {
            return Err(Error::not_implemented("test without callable"));
        };
        let test = test.clone();
        let Some(native) = self.env.natives().get_test(test.dynamic_name()).cloned() else {
            return Err(Error::not_implemented(format!(
                "test {}",
                test.dynamic_name()
            )));
        };
        let args = self.eval_args(node.node("arguments"), scope)?;
        self.run_native(
            &native,
            Some(input),
            args,
            "test",
            test.name(),
            test.arguments(),
            node,
            scope,
        )
    }
}
