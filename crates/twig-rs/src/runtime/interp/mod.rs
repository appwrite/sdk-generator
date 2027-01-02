//! The interpreter state, template display (inheritance) and error locating.

mod attr;
mod blocks;
mod call;
mod call_plan;
mod destructure;
mod expr;
mod feature_hint;
mod for_loop;
mod include;
mod loop_scan;
mod lower;
mod macros;
mod ops;
mod peek;
mod sandbox;
mod stmt;
mod tests_expr;

use super::scope::{BlockTable, Scope, empty_blocks};
use super::template::Template;
use crate::ast::LINE_UNKNOWN;
use crate::deprecation::Deprecation;
use crate::env::Environment;
use crate::error::{Error, ErrorKind};
use crate::value::{Access, Array, Value};
use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Arc;

/// Maximum nesting of template displays and closure calls.
const MAX_DEPTH: usize = 200;

/// Executes templates against an [`Environment`].
pub struct Interp<'e> {
    pub(crate) env: &'e Environment,
    /// The output buffer stack; `out[0]` is the main output.
    pub(crate) out: Vec<String>,
    /// The top-level streaming sink, absent for string rendering.
    writer: Option<&'e mut dyn std::io::Write>,
    /// Reused for small streamed values and escaped chunks.
    scratch: String,
    /// The line of the statement or call being evaluated (for error locations).
    pub(crate) line: usize,
    pub(crate) deprecations: Vec<Deprecation>,
    /// `$this->macros` per template (keyed by `Template::id`): namespaces imported in a body.
    pub(crate) global_macros: HashMap<u64, super::scope::Macros>,
    /// Renders in progress of the templates that import macros in their body.
    active_imports: HashMap<u64, usize>,
    /// Immutable own-block tables shared across lookups in this render.
    pub(crate) own_block_tables: HashMap<u64, Arc<BlockTable>>,
    /// Inside `{% sandbox %}` or a sandboxed include (the global mode lives on the environment).
    pub(crate) sandboxed: bool,
    /// Templates whose constant parent was loaded (`$this->parent !== null`).
    pub(crate) warm_parents: std::collections::HashSet<u64>,
    /// Templates whose `use` tags were already checked against the sandbox.
    pub(crate) traits_checked: std::collections::HashSet<u64>,
    /// Names whose freshness was already checked in this render (`auto_reload`).
    pub(crate) fresh_seen: std::collections::HashSet<String>,
    depth: usize,
    steps: u64,
    out_bytes: usize,
    limits: crate::env::Limits,
    #[cfg(feature = "date")]
    _timezone_scope: Option<crate::ext::core::date::ActiveTimezoneGuard>,
}

impl<'e> Interp<'e> {
    /// An interpreter for `env`.
    pub fn new(env: &'e Environment) -> Self {
        Self::create(env, None)
    }

    /// An interpreter that streams its top-level output to `writer`.
    pub(crate) fn with_writer(env: &'e Environment, writer: &'e mut dyn std::io::Write) -> Self {
        Self::create(env, Some(writer))
    }

    fn create(env: &'e Environment, writer: Option<&'e mut dyn std::io::Write>) -> Self {
        // A render is to the loader's lookup caches what a request is in PHP.
        env.refresh_loader();
        Interp {
            env,
            out: vec![String::new()],
            writer,
            scratch: String::with_capacity(256),
            line: 0,
            deprecations: Vec::new(),
            global_macros: HashMap::new(),
            active_imports: HashMap::new(),
            own_block_tables: HashMap::new(),
            sandboxed: false,
            warm_parents: std::collections::HashSet::new(),
            traits_checked: std::collections::HashSet::new(),
            fresh_seen: std::collections::HashSet::new(),
            depth: 0,
            steps: 0,
            out_bytes: 0,
            #[cfg(feature = "date")]
            _timezone_scope: crate::ext::core::date::ActiveTimezoneGuard::enter(
                env.core_config().timezone_database.as_ref(),
            ),
            limits: env.limits(),
        }
    }

    /// The environment.
    pub fn environment(&self) -> &'e Environment {
        self.env
    }

    /// The access chokepoint: every conversion, property read and method call on a host
    /// object goes through it, bound to the sandbox policy while the sandbox is active.
    pub(crate) fn access(&self) -> Access<'e> {
        match &self.env.sandbox {
            Some(config) if self.is_sandboxed() => Access::with_policy(&config.policy),
            _ => Access::open(),
        }
    }

    /// The access chokepoint for natives.
    pub fn environment_access(&self) -> Access<'e> {
        self.access()
    }

    /// Records a deprecation.
    pub fn deprecate(&mut self, d: Deprecation) {
        self.deprecations.push(d);
    }

    /// Drains the recorded deprecations.
    pub fn take_deprecations(&mut self) -> Vec<Deprecation> {
        std::mem::take(&mut self.deprecations)
    }

    /// Drains the output buffer.
    pub fn take_output(&mut self) -> String {
        std::mem::take(&mut self.out[0])
    }

    /// Counts one unit of work (statement, loop iteration, call) against `Limits::max_steps` and
    /// checks the output budget.
    pub(crate) fn tick(&mut self) -> Result<(), Error> {
        self.steps = self.steps.saturating_add(1);
        if self.steps > self.limits.max_steps {
            return Err(Error::runtime(format!(
                "The template exceeded the execution limit of {} steps.",
                self.limits.max_steps
            )));
        }
        if self.out_bytes > self.limits.max_output_bytes {
            return Err(Error::runtime(format!(
                "The template output exceeded the limit of {} bytes.",
                self.limits.max_output_bytes
            )));
        }
        Ok(())
    }

    pub(crate) fn echo(&mut self, s: &str) -> Result<(), Error> {
        self.add_output_bytes(s.len())?;
        if self.out.len() == 1
            && let Some(writer) = &mut self.writer
        {
            return writer
                .write_all(s.as_bytes())
                .map_err(|e| Error::runtime(format!("Output write failed: {e}")));
        }
        if let Some(buf) = self.out.last_mut() {
            buf.push_str(s);
        }
        Ok(())
    }

    pub(crate) fn add_output_bytes(&mut self, bytes: usize) -> Result<(), Error> {
        let total = self.out_bytes.saturating_add(bytes);
        if total > self.limits.max_output_bytes {
            return Err(Error::runtime(format!(
                "The template output exceeded the limit of {} bytes.",
                self.limits.max_output_bytes
            )));
        }
        self.out_bytes = total;
        Ok(())
    }

    pub(crate) fn finish_output_write(&mut self, start: usize) -> Result<(), Error> {
        let added = self
            .out
            .last()
            .map_or(0, |buf| buf.len().saturating_sub(start));
        if let Err(e) = self.add_output_bytes(added) {
            if let Some(buf) = self.out.last_mut() {
                buf.truncate(start);
            }
            return Err(e);
        }
        Ok(())
    }

    /// Runs `f` with a fresh output buffer and returns what it printed.
    pub(crate) fn capture<T>(
        &mut self,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<(T, String), Error> {
        self.capture_with_capacity(0, f)
    }

    /// [`capture`](Self::capture) with an initial buffer size (the size of the previous result).
    pub(crate) fn capture_with_capacity<T>(
        &mut self,
        capacity: usize,
        f: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<(T, String), Error> {
        self.out.push(String::with_capacity(capacity));
        let r = f(self);
        let text = self.out.pop().unwrap_or_default();
        r.map(|v| (v, text))
    }

    /// Adds the template name and line to an error that does not have them yet.
    pub(crate) fn locate(&self, mut e: Error, scope: &Scope, line: usize) -> Error {
        if e.kind() == ErrorKind::NotImplemented {
            return e;
        }
        if e.template_name().is_none() && !scope.in_macro {
            e.set_source(Some(&scope.tpl.source));
            if e.template_line().is_none() {
                let l = if line == LINE_UNKNOWN || line == 0 {
                    self.line
                } else {
                    line
                };
                if l != LINE_UNKNOWN && l != 0 {
                    e.set_template_line(Some(l));
                }
            }
        }
        e
    }

    pub(crate) fn runtime_error(
        &self,
        scope: &Scope,
        message: impl Into<String>,
        line: usize,
    ) -> Error {
        let line = if line == LINE_UNKNOWN { 0 } else { line };
        let mut e = Error::runtime(message).in_source(&scope.tpl.source);
        if line > 0 {
            e = e.at_line(line);
        }
        e
    }

    /// `Template::display()`: runs the template, delegating to the parent when it extends one.
    pub(crate) fn display(
        &mut self,
        tpl: &Arc<Template>,
        scope: &mut Scope,
        blocks: Arc<BlockTable>,
    ) -> Result<(), Error> {
        if self.depth >= MAX_DEPTH {
            return Err(Error::runtime("Maximum template nesting level reached."));
        }
        self.tick()?;
        self.depth += 1;
        let r = self.ensure_security_checked(tpl);
        let r = r.and_then(|()| {
            if !tpl.imports_macros {
                return self.display_inner(tpl, scope, blocks);
            }
            *self.active_imports.entry(tpl.id).or_default() += 1;
            let r = self.display_inner(tpl, scope, blocks);
            self.release_imports(tpl.id);
            r
        });
        self.depth -= 1;
        r.map_err(|e| self.locate(e, scope, self.line))
    }

    /// Forgets the body imports of a template once no render of it is in progress.
    fn release_imports(&mut self, template: u64) {
        if let Some(active) = self.active_imports.get_mut(&template) {
            *active -= 1;
            if *active == 0 {
                self.active_imports.remove(&template);
                self.global_macros.remove(&template);
            }
        }
    }

    fn display_inner(
        &mut self,
        tpl: &Arc<Template>,
        scope: &mut Scope,
        blocks: Arc<BlockTable>,
    ) -> Result<(), Error> {
        let table = if blocks.is_empty() && tpl.has_no_blocks() {
            self.ensure_traits_allowed(tpl)?;
            blocks
        } else if blocks.is_empty() {
            self.template_blocks(tpl)?.all
        } else {
            let mut table = self.template_blocks(tpl)?.all.as_ref().clone();
            for (name, owner) in blocks.iter() {
                table.insert(name.clone(), owner.clone());
            }
            Arc::new(table)
        };
        scope.tpl = tpl.clone();
        scope.blocks = table.clone();
        scope.macros = self.macros_of(tpl);
        if let Some(parent_expr) = tpl.parent_node() {
            if let Some(body) = tpl.body() {
                self.exec(body, scope)?;
            }
            if parent_expr.kind() == crate::ast::NodeKind::ConstantExpression {
                self.warm_parents.insert(tpl.id);
            }
            let parent = self.resolve_parent(parent_expr, scope)?;
            let mut pscope = Scope::new(std::mem::take(&mut scope.ctx), parent.clone());
            pscope.locals = std::mem::take(&mut scope.locals);
            let r = self.display(&parent, &mut pscope, table);
            scope.ctx = pscope.ctx;
            scope.locals = pscope.locals;
            r
        } else if let Some(body) = tpl.body() {
            self.exec(body, scope)
        } else {
            Ok(())
        }
    }

    pub(crate) fn render(&mut self, tpl: &Arc<Template>, context: Array) -> Result<String, Error> {
        let mut scope = Scope::new(context, tpl.clone());
        self.display(tpl, &mut scope, empty_blocks())?;
        self.add_output_bytes(0)?;
        Ok(self.take_output())
    }

    pub(crate) fn render_to_writer(
        &mut self,
        tpl: &Arc<Template>,
        context: Array,
    ) -> Result<(), Error> {
        let mut scope = Scope::new(context, tpl.clone());
        self.display(tpl, &mut scope, empty_blocks())?;
        self.add_output_bytes(0)
    }

    /// Calls a closure value with positional arguments.
    pub(crate) fn call_closure(
        &mut self,
        f: &Value,
        args: Vec<Value>,
        line: usize,
    ) -> Result<Value, Error> {
        let Value::Object(o) = f else {
            return Err(Error::runtime("The callable is not a closure.").at_line(line));
        };
        let Some(c) = o.as_any().downcast_ref::<super::closure::Closure>() else {
            return match self.access().invoke(&**o, &args) {
                Ok(Some(v)) => Ok(v),
                Ok(None) => Err(Error::runtime("The callable is not a closure.").at_line(line)),
                Err(e) => Err(if e.template_line().is_none() {
                    e.at_line(line)
                } else {
                    e
                }),
            };
        };
        if self.depth >= MAX_DEPTH {
            return Err(Error::runtime("Maximum nesting level reached."));
        }
        self.tick()?;
        let mut scope = c.take_scope();
        let mut args = args.into_iter();
        {
            let ctx = std::sync::Arc::make_mut(&mut scope.ctx);
            for key in &c.def.keys {
                ctx.set(key, args.next().unwrap_or(Value::Null));
            }
        }
        self.depth += 1;
        let r = self.eval(&c.def.expr, &mut scope);
        self.depth -= 1;
        c.put_scope(scope);
        r
    }
}

impl Interp<'_> {
    /// `Template::renderBlock()`.
    pub(crate) fn render_block(
        &mut self,
        tpl: &Arc<Template>,
        name: &str,
        ctx: Array,
    ) -> Result<String, Error> {
        let mut scope = Scope::new(ctx, tpl.clone());
        let table = self.template_blocks(tpl)?.all;
        scope.blocks = table;
        let ((), text) = self.capture(|this| this.display_block(name, &mut scope, true))?;
        self.add_output_bytes(0)?;
        Ok(text)
    }
}
