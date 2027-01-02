//! `import`, `from` and macro calls (`Twig\MacroNamespace`).

use super::Interp;
use super::lower::{self, Lowered, macro_var_name};
use crate::ast::{Node, NodeKind as K};
use crate::deprecation::Deprecation;
use crate::error::Error;
use crate::runtime::macros::plan_call;
use crate::runtime::scope::{Scope, empty_array};
use crate::runtime::template::Template;
use crate::value::{Array, Markup, Value, php};
use std::sync::Arc;
use std::sync::atomic::Ordering;

const MACRO_REFERENCE_CLASS: &str = "Twig\\Node\\Expression\\MacroReferenceExpression";

impl Interp<'_> {
    /// `$macros = $this->macros` for template `tpl`.
    pub(crate) fn macros_of(&self, tpl: &Template) -> crate::runtime::scope::Macros {
        self.global_macros.get(&tpl.id).cloned().unwrap_or_default()
    }

    /// `{% import %}` and `{% from %}`: binds a macro namespace.
    pub(crate) fn exec_import(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        let (Some(expr), Some(assign)) = (node.node("expr"), node.node("var")) else {
            return Ok(());
        };
        let name = assign.node("var").map(macro_var_name).unwrap_or_default();
        let is_self = expr.kind() == K::ContextVariable && expr.name_attr() == Some("_self");
        let ns = if is_self {
            scope.tpl.clone()
        } else {
            let v = self.eval(expr, scope)?;
            self.resolve_template(&v, scope, node.line())?
        };
        if assign.flag("global") {
            self.global_macros
                .entry(scope.tpl.id)
                .or_default()
                .insert(name.clone(), ns.clone());
        }
        scope.macros.insert(name, ns);
        Ok(())
    }

    /// The namespace a `MacroVariable` refers to (`throwUninitializedMacroNamespace`).
    fn macro_namespace(&self, var: &Node, scope: &Scope) -> Result<Arc<Template>, Error> {
        self.macro_namespace_named(&macro_var_name(var), var, scope)
    }

    fn macro_namespace_named(
        &self,
        name: &str,
        var: &Node,
        scope: &Scope,
    ) -> Result<Arc<Template>, Error> {
        if name == "_self" {
            return Ok(scope.tpl.clone());
        }
        scope.macros.get(name).cloned().ok_or_else(|| {
            self.runtime_error(
                scope,
                format!(
                    "Macros imported in the body of template \"{}\" are not available because the body was not rendered; move the \"import\" or \"from\" tag inside the block or the macro that uses it.",
                    scope.tpl.name()
                ),
                var.line(),
            )
        })
    }

    fn macro_name(&mut self, node: &Node, scope: &mut Scope) -> Result<String, Error> {
        match node.node("name") {
            Some(n) => {
                let v = self.eval(n, scope)?;
                php::to_php_string(&self.access(), &v).map_err(Error::from)
            }
            None => Ok(node.name_attr().unwrap_or_default().to_owned()),
        }
    }

    /// `MacroReferenceExpression` evaluated as a call.
    pub(crate) fn eval_macro_call(
        &mut self,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        self.line = node.line();
        let Some(tvar) = node.node("template") else {
            return Ok(Value::Null);
        };
        let Lowered::MacroRef(info) = &lower::meta(node, self.env).op else {
            return Ok(Value::Null);
        };
        let ns = self.macro_namespace_named(&info.ns_name, tvar, scope)?;
        let dynamic;
        let name: &str = match &info.name {
            Some(n) => n,
            None => {
                dynamic = self.macro_name(node, scope)?;
                &dynamic
            }
        };
        let line = node.line();
        if let Some(macro_node) = ns.macro_node(name)
            && let Lowered::Macro(def) = &lower::meta(macro_node, self.env).op
            && def.sig.variadic.is_none()
            && node.node("arguments").is_none_or(Self::is_positional_only)
        {
            let arguments = node.node("arguments");
            let count = arguments.map_or(0, |args| args.children().len() / 2);
            let required = def
                .sig
                .args
                .iter()
                .rposition(|arg| !arg.has_default)
                .map_or(0, |index| index + 1);
            if count >= required && count <= def.sig.args.len() {
                return self.invoke_macro_positional(&ns, macro_node, def, arguments, scope, line);
            }
        }
        let args = match node.node("arguments") {
            Some(a) => match self.eval(a, scope)? {
                Value::Array(arr) => arr,
                _ => empty_array(),
            },
            None => empty_array(),
        };
        self.line = line;
        let result = self.macro_call(&ns, name, &args, scope, line);
        // A failure inside the macro is located at the call site (`Error::guess()`).
        self.line = line;
        result
    }

    fn is_positional_only(arguments: &Node) -> bool {
        let items = arguments.children();
        items.len().is_multiple_of(2)
            && items
                .as_chunks::<2>()
                .0
                .iter()
                .enumerate()
                .all(|(index, pair)| {
                    let key = &pair[0].1;
                    let value = &pair[1].1;
                    key.kind() == K::ConstantExpression
                        && key.attr("value").and_then(|value| value.as_int()) == Some(index as i64)
                        && !matches!(value.kind(), K::SpreadUnary | K::EmptyExpression)
                })
    }

    fn invoke_macro_positional(
        &mut self,
        owner: &Arc<Template>,
        node: &Node,
        def: &super::lower::MacroDef,
        arguments: Option<&Node>,
        caller: &mut Scope,
        line: usize,
    ) -> Result<Value, Error> {
        let globals = self.env.globals();
        let mut ctx = Array::with_capacity(def.sig.args.len() + 1 + globals.len());
        let count = arguments.map_or(0, |args| args.children().len() / 2);
        if let Some(arguments) = arguments {
            for (index, pair) in arguments.children().as_chunks::<2>().0.iter().enumerate() {
                let value = self.eval(&pair[1].1, caller)?;
                ctx.insert(def.keys[index].clone(), value);
            }
            if ctx.depth() >= self.limits.max_value_depth {
                return Err(self.runtime_error(
                    caller,
                    format!(
                        "Arrays cannot be nested more than {} levels deep.",
                        self.limits.max_value_depth
                    ),
                    arguments.line(),
                ));
            }
        }
        self.line = line;
        let result = (|| {
            self.ensure_security_checked(owner)?;
            let mut scope = Scope::new(empty_array(), owner.clone());
            scope.in_macro = true;
            scope.macros = self.macros_of(owner);
            for (arg, key) in def.sig.args.iter().zip(&def.keys).skip(count) {
                let value = self.eval(&arg.default, &mut scope)?;
                ctx.insert(key.clone(), value);
            }
            ctx.insert(def.bucket_key.clone(), Value::Array(empty_array()));
            for (key, value) in globals.iter() {
                if !ctx.contains_key(key) {
                    ctx.insert(key.clone(), value.clone());
                }
            }
            scope.ctx = Arc::new(ctx);
            self.run_macro(node, def, scope)
        })();
        self.line = line;
        result
    }

    /// `MacroReferenceExpression` under the `defined` test (`MacroNamespace::has()`).
    pub(crate) fn eval_macro_defined(
        &mut self,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<bool, Error> {
        let Some(tvar) = node.node("template") else {
            return Ok(false);
        };
        let ns = self.macro_namespace(tvar, scope)?;
        let name = self.macro_name(node, scope)?;
        let ctx = scope.ctx.clone();
        self.macro_has(&ns, &name, &ctx)
    }

    /// `MacroNamespace::has()`; lookup errors count as "not defined" for the host API.
    pub(crate) fn has_macro(&mut self, ns: &Arc<Template>, name: &str, ctx: &Array) -> bool {
        self.macro_has(ns, name, ctx).unwrap_or(false)
    }

    fn macro_has(&mut self, ns: &Arc<Template>, name: &str, ctx: &Array) -> Result<bool, Error> {
        let (ns, name) = (ns.clone(), name.to_owned());
        if let Some((declared, tpl_name)) = self.find_declared_name(&ns, &name, ctx)? {
            if declared != name {
                self.deprecate(Deprecation::twig(
                    "3.29",
                    format!(
                        "Testing whether the macro \"{declared}\" (defined in template \"{tpl_name}\") is defined as \"{name}\" is deprecated; macro names will be case-sensitive in Twig 4.0 and this test will return false."
                    ),
                ));
            }
            return Ok(true);
        }
        let Some(bare) = name.strip_prefix("macro_") else {
            return Ok(false);
        };
        if self.find_declared_name(&ns, bare, ctx)?.is_none() {
            return Ok(false);
        }
        self.deprecate(Deprecation::twig(
            "3.29",
            format!(
                "Testing whether the macro \"{bare}\" is defined via the \"macro_\"-prefixed name \"{name}\" is deprecated; pass the bare macro name to \"{MACRO_REFERENCE_CLASS}\" instead."
            ),
        ));
        Ok(true)
    }

    /// `Template::getParent($context)` as seen from a macro namespace.
    pub(crate) fn parent_namespace(
        &mut self,
        ns: &Arc<Template>,
        ctx: &Array,
    ) -> Result<Option<Arc<Template>>, Error> {
        let Some(expr) = ns.parent_node().cloned() else {
            return Ok(None);
        };
        let mut sc = Scope::new(ctx.clone(), ns.clone());
        sc.macros = self.macros_of(ns);
        self.resolve_parent(&expr, &mut sc).map(Some)
    }

    /// `MacroNamespace::findDeclaredName()`: `(declared name, template name)`.
    fn find_declared_name(
        &mut self,
        ns: &Arc<Template>,
        name: &str,
        ctx: &Array,
    ) -> Result<Option<(String, String)>, Error> {
        let mut cur = ns.clone();
        let mut seen = Vec::new();
        loop {
            if seen.contains(&cur.id) {
                return Err(Error::runtime(format!(
                    "Circular template inheritance detected while resolving macro in \"{}\".",
                    cur.name()
                )));
            }
            seen.push(cur.id);
            if cur.macro_node(name).is_some() {
                return Ok(Some((name.to_owned(), cur.name().to_owned())));
            }
            if let Some((declared, _)) = cur
                .macros()
                .into_iter()
                .find(|(d, _)| d.eq_ignore_ascii_case(name))
            {
                return Ok(Some((declared.to_owned(), cur.name().to_owned())));
            }
            match self.parent_namespace(&cur, ctx)? {
                Some(p) => cur = p,
                None => return Ok(None),
            }
        }
    }

    /// `MacroNamespace::getDeclared()`: the declared name when `ns` itself declares the macro.
    fn get_declared(&mut self, ns: &Arc<Template>, name: &str) -> Result<Option<String>, Error> {
        if ns.macro_node(name).is_some() {
            self.ensure_security_checked(ns)?;
            return Ok(Some(name.to_owned()));
        }
        let found = ns
            .macros()
            .into_iter()
            .find(|(d, _)| d.eq_ignore_ascii_case(name))
            .map(|(d, _)| d.to_owned());
        if let Some(declared) = &found {
            self.deprecate(Deprecation::twig(
                "3.29",
                format!(
                    "Calling the macro \"{declared}\" (defined in template \"{}\") as \"{name}\" is deprecated; macro names will be case-sensitive in Twig 4.0.",
                    ns.name()
                ),
            ));
            self.ensure_security_checked(ns)?;
        }
        Ok(found)
    }

    /// `MacroNamespace::resolve()`: the owner and declared name, searching the parent chain.
    fn resolve_macro(
        &mut self,
        ns: &Arc<Template>,
        name: &str,
        ctx: &Array,
    ) -> Result<Option<(Arc<Template>, String)>, Error> {
        let mut cur = ns.clone();
        let mut seen = Vec::new();
        loop {
            if seen.contains(&cur.id) {
                return Err(Error::runtime(format!(
                    "Circular template inheritance detected while resolving macro in \"{}\".",
                    cur.name()
                )));
            }
            seen.push(cur.id);
            if let Some(declared) = self.get_declared(&cur, name)? {
                return Ok(Some((cur, declared)));
            }
            match self.parent_namespace(&cur, ctx)? {
                Some(p) => cur = p,
                None => return Ok(None),
            }
        }
    }

    /// `MacroNamespace::call()`.
    pub(crate) fn macro_call(
        &mut self,
        ns: &Arc<Template>,
        name: &str,
        args: &Array,
        scope: &Scope,
        line: usize,
    ) -> Result<Value, Error> {
        // The macro is declared by `ns` under exactly this name (`get_declared()`'s first branch).
        if ns.macro_node(name).is_some() {
            self.ensure_security_checked(ns)?;
            return self.invoke_macro(ns, name, args, scope, line);
        }
        let ctx = scope.ctx.clone();
        let mut target = match self.get_declared(ns, name)? {
            Some(declared) => Some((ns.clone(), declared)),
            None => match self.parent_namespace(ns, &ctx)? {
                Some(parent) => self.resolve_macro(&parent, name, &ctx)?,
                None => None,
            },
        };
        if target.is_none()
            && let Some(bare) = name.strip_prefix("macro_")
            && let Some(found) = self.resolve_macro(ns, bare, &ctx)?
        {
            self.deprecate(Deprecation::twig(
                "3.29",
                format!(
                    "Calling the macro \"{bare}\" via the \"macro_\"-prefixed name \"{name}\" is deprecated; pass the bare macro name to \"{MACRO_REFERENCE_CLASS}\" instead."
                ),
            ));
            target = Some(found);
        }
        let Some((owner, declared)) = target else {
            return Err(self.runtime_error(
                scope,
                format!(
                    "Macro \"{name}\" is not defined in template \"{}\".",
                    ns.name()
                ),
                line,
            ));
        };
        self.invoke_macro(&owner, &declared, args, scope, line)
    }

    /// `TwigMacro::callLegacy()` and the compiled macro closure.
    fn invoke_macro(
        &mut self,
        owner: &Arc<Template>,
        declared: &str,
        args: &Array,
        caller: &Scope,
        line: usize,
    ) -> Result<Value, Error> {
        let Some(node) = owner.macro_node(declared) else {
            return Ok(Value::Null);
        };
        let Lowered::Macro(def) = &lower::meta(node, self.env).op else {
            return Ok(Value::Null);
        };
        let sig = &def.sig;
        let plan = plan_call(sig, args, caller.tpl.name(), line)
            .map_err(|m| self.runtime_error(caller, m, line))?;
        for message in plan.deprecations {
            self.deprecate(Deprecation::twig("3.29", message));
        }
        let mut scope = Scope::new(empty_array(), owner.clone());
        scope.in_macro = true;
        scope.macros = self.macros_of(owner);
        let globals = self.env.globals();
        let mut ctx = Array::with_capacity(sig.args.len() + 1 + globals.len());
        for ((arg, key), value) in sig.args.iter().zip(&def.keys).zip(plan.values) {
            let v = match value {
                Some(v) => v,
                None => self.eval(&arg.default, &mut scope)?,
            };
            ctx.insert(key.clone(), v);
        }
        ctx.insert(
            def.bucket_key.clone(),
            if plan.bucket.is_empty() {
                Value::Array(empty_array())
            } else {
                Value::array(plan.bucket)
            },
        );
        for (k, v) in globals.iter() {
            if !ctx.contains_key(k) {
                ctx.insert(k.clone(), v.clone());
            }
        }
        scope.ctx = Arc::new(ctx);
        self.run_macro(node, def, scope)
    }

    fn run_macro(
        &mut self,
        node: &Node,
        def: &super::lower::MacroDef,
        mut scope: Scope,
    ) -> Result<Value, Error> {
        let Some(body) = node.node("body") else {
            return Ok(Value::str(""));
        };
        if self.depth >= super::MAX_DEPTH {
            return Err(Error::runtime("Maximum template nesting level reached."));
        }
        self.tick()?;
        self.depth += 1;
        let r = self.capture_with_capacity(def.hint.load(Ordering::Relaxed), |this| {
            this.exec(body, &mut scope)
        });
        self.depth -= 1;
        let ((), text) = r?;
        def.hint.store(text.len(), Ordering::Relaxed);
        Ok(if text.is_empty() {
            Value::str("")
        } else {
            Value::Markup(Arc::new(Markup::new(text)))
        })
    }
}
