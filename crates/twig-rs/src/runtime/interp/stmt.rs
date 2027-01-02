//! Statement nodes.

use super::Interp;
use super::lower::{self, EscapeCfg, Lowered};
use crate::ast::{Attr, Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::value::php;
use crate::value::{Markup, Value};
use std::io::Write as _;
use std::sync::Arc;

impl Interp<'_> {
    pub(crate) fn exec(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.tick()?;
        match node.kind() {
            K::BodyNode | K::Nodes | K::ForElseNode => {
                for (_, child) in node.children() {
                    self.exec(child, scope)?;
                }
                Ok(())
            }
            K::TextNode => {
                if let Some(Attr::Str(s)) = node.attr("data")
                    && !node.flag("is_output_suppressed")
                {
                    self.echo(s)?;
                }
                Ok(())
            }
            K::PrintNode => {
                self.line = node.line();
                let Some(expr) = node.node("expr") else {
                    return Ok(());
                };
                if let Lowered::Print(plan) = &lower::meta(node, self.env).op
                    && let Some(cfg) = &plan.escape
                    && let Some(inner) = expr.node("node")
                {
                    return self.print_escaped(expr, inner, cfg, scope);
                }
                if let Some(v) = self.peek(expr, scope) {
                    return self.echo_value(v);
                }
                let v = self.eval(expr, scope)?;
                self.echo_value(&v)
            }
            K::SetNode => self.exec_set(node, scope),
            K::IfNode => self.exec_if(node, scope),
            K::ForNode => self.exec_for(node, scope),
            K::WithNode => self.exec_with(node, scope),
            K::DoNode => {
                self.line = node.line();
                if let Some(e) = node.node("expr") {
                    self.eval(e, scope)?;
                }
                Ok(())
            }
            K::AutoEscapeNode => match node.node("body") {
                Some(b) => self.exec(b, scope),
                None => Ok(()),
            },
            K::SandboxNode => {
                self.line = node.line();
                let Some(body) = node.node("body") else {
                    return Ok(());
                };
                if self.is_sandboxed() {
                    return self.exec(body, scope);
                }
                self.with_sandbox(|this| this.exec(body, scope))
            }
            K::BlockReferenceNode => {
                self.line = node.line();
                let name = node.name_attr().unwrap_or_default().to_owned();
                self.display_block(&name, scope, true)
            }
            K::DeprecatedNode => self.exec_deprecated(node, scope),
            K::FlushNode
            | K::EmptyNode
            | K::TypesNode
            | K::TypeNode
            | K::ConfigNode
            | K::BlockNode
            | K::MacroNode
            | K::MacrosNode
            | K::MacroDeclarationNode
            | K::CheckSecurityNode
            | K::CheckSecurityCallNode
            | K::CheckToStringNode
            | K::ForLoopNode => Ok(()),
            K::ImportNode => self.exec_import(node, scope),
            K::IncludeNode => self.exec_include(node, scope),
            K::EmbedNode => self.exec_embed(node, scope),
            K::ModuleNode => Err(Error::not_implemented("nested module")),
            other => Err(Error::not_implemented(format!(
                "statement {}",
                other.php_name()
            ))),
        }
    }

    pub(crate) fn echo_value(&mut self, v: &Value) -> Result<(), Error> {
        match v {
            Value::Str(s) => self.echo(s),
            Value::Markup(m) => self.echo(m.content()),
            Value::Null | Value::Bool(false) => Ok(()),
            Value::Float(f) => {
                if self.out.len() == 1 && self.writer.is_some() {
                    self.scratch.clear();
                    php::float_to_string_into(*f, &mut self.scratch);
                    let len = self.scratch.len();
                    self.add_output_bytes(len)?;
                    if let Some(writer) = &mut self.writer {
                        writer
                            .write_all(self.scratch.as_bytes())
                            .map_err(|e| Error::runtime(format!("Output write failed: {e}")))?;
                    }
                    Ok(())
                } else if let Some(buf) = self.out.last_mut() {
                    let start = buf.len();
                    php::float_to_string_into(*f, buf);
                    self.finish_output_write(start)
                } else {
                    Ok(())
                }
            }
            Value::Int(i) => {
                use std::fmt::Write;
                if self.out.len() == 1 && self.writer.is_some() {
                    self.scratch.clear();
                    let _ = write!(self.scratch, "{i}");
                    let len = self.scratch.len();
                    self.add_output_bytes(len)?;
                    if let Some(writer) = &mut self.writer {
                        writer
                            .write_all(self.scratch.as_bytes())
                            .map_err(|e| Error::runtime(format!("Output write failed: {e}")))?;
                    }
                    Ok(())
                } else if let Some(buf) = self.out.last_mut() {
                    let start = buf.len();
                    let _ = write!(buf, "{i}");
                    self.finish_output_write(start)
                } else {
                    Ok(())
                }
            }
            other => {
                let s = php::to_php_string(&self.access(), other).map_err(Error::from)?;
                self.echo(&s)
            }
        }
    }

    fn echo_html(&mut self, plain: &str) -> Result<(), Error> {
        let mut start = 0;
        while start < plain.len() {
            let mut end = (start + 256).min(plain.len());
            while !plain.is_char_boundary(end) {
                end -= 1;
            }
            self.scratch.clear();
            crate::escaper::escape_html_into(&plain[start..end], &mut self.scratch);
            let len = self.scratch.len();
            self.add_output_bytes(len)?;
            if let Some(writer) = &mut self.writer {
                writer
                    .write_all(self.scratch.as_bytes())
                    .map_err(|e| Error::runtime(format!("Output write failed: {e}")))?;
            } else if let Some(buf) = self.out.last_mut() {
                buf.push_str(&self.scratch);
            }
            start = end;
        }
        Ok(())
    }

    /// `{{ expr }}` where the printed expression is the `escape` filter with constant
    /// arguments (the automatic escaper): escapes straight into the output buffer.
    fn print_escaped(
        &mut self,
        filter: &Node,
        inner: &Node,
        cfg: &EscapeCfg,
        scope: &mut Scope,
    ) -> Result<(), Error> {
        let line = filter.line();
        self.line = line;
        let owned;
        let v: &Value = match self.peek(inner, scope) {
            Some(v) => v,
            None => {
                owned = self.eval(inner, scope)?;
                self.line = line;
                &owned
            }
        };
        let plain = match v {
            Value::Str(s) => &**s,
            Value::Markup(m) => {
                if cfg.auto && m.is_safe_for(&cfg.strategy) {
                    self.echo(m.content())?;
                    return Ok(());
                }
                m.content()
            }
            Value::Null | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Array(_)
                if cfg.builtin =>
            {
                return self.echo_value(v);
            }
            _ => return self.print_escaped_generic(filter, &v.clone(), cfg, scope),
        };
        if plain.is_empty() {
            return Ok(());
        }
        if cfg.html {
            if self.out.len() == 1 && self.writer.is_some() {
                self.echo_html(plain)?;
            } else if let Some(buf) = self.out.last_mut() {
                let start = buf.len();
                crate::escaper::escape_html_into(plain, buf);
                self.finish_output_write(start)?;
            }
            return Ok(());
        }
        let escaped = self
            .env
            .escaper_runtime()
            .escape_str(plain, &cfg.strategy, &self.env.options().charset)
            .map_err(|e| self.locate(e.at_line(line), scope, line))?;
        self.echo(&escaped)?;
        Ok(())
    }

    /// Host objects and the rare cases: the `escape` native itself.
    fn print_escaped_generic(
        &mut self,
        filter: &Node,
        v: &Value,
        cfg: &EscapeCfg,
        scope: &mut Scope,
    ) -> Result<(), Error> {
        let line = filter.line();
        let call = crate::runtime::Call {
            interp: self,
            scope,
            line,
            name: "escape",
            wildcards: &[],
        };
        let r = crate::escaper::escape_value(
            &call,
            v,
            &cfg.strategy_value,
            &Value::Null,
            &Value::Bool(cfg.auto),
        );
        let out = r.map_err(|e| self.locate(e, scope, line))?;
        self.echo_value(&out)
    }

    fn exec_if(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        if let Some(tests) = node.node("tests") {
            let items = tests.children();
            let mut i = 0;
            while i + 1 < items.len() {
                let truthy = match self.peek(&items[i].1, scope) {
                    Some(v) => php::truthy(v),
                    None => php::truthy(&self.eval(&items[i].1, scope)?),
                };
                if truthy {
                    return self.exec(&items[i + 1].1, scope);
                }
                i += 2;
            }
        }
        match node.node("else") {
            Some(e) => self.exec(e, scope),
            None => Ok(()),
        }
    }

    fn assign(&mut self, target: &Node, value: Value, scope: &mut Scope) -> Result<(), Error> {
        match target.kind() {
            K::LocalVariable | K::MacroVariable => {
                let name = match target.attr("name") {
                    Some(Attr::Str(s)) => s.clone(),
                    Some(Attr::Int(i)) => i.to_string(),
                    _ => String::new(),
                };
                scope.locals.insert(name, value);
            }
            _ => {
                let name = target.name_attr().unwrap_or_default();
                scope.set(name, value);
            }
        }
        Ok(())
    }

    fn exec_set(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        if let Lowered::Set(info) = &lower::meta(node, self.env).op
            && let Some(values) = node.node("values")
        {
            let mut v = if info.capture || values.kind() != K::Nodes {
                self.eval(values, scope)?
            } else {
                match values.children().first() {
                    Some((_, v)) => self.eval(v, scope)?,
                    None => Value::Null,
                }
            };
            if info.safe && !info.capture {
                let s = php::to_php_string(&self.access(), &v).map_err(Error::from)?;
                v = if s.is_empty() {
                    Value::str("")
                } else {
                    Value::Markup(std::sync::Arc::new(Markup::new(s)))
                };
            }
            Arc::make_mut(&mut scope.ctx).set(&info.key, v);
            return Ok(());
        }
        let (Some(names), Some(values)) = (node.node("names"), node.node("values")) else {
            return Ok(());
        };
        let targets: Vec<&Node> = if names.kind() == K::Nodes {
            names.children().iter().map(|(_, n)| n).collect()
        } else {
            vec![names]
        };
        let capture = node.flag("capture");
        let safe = node.flag("safe");
        if targets.len() > 1 {
            let mut vals = Vec::new();
            for (_, v) in values.children() {
                vals.push(self.eval(v, scope)?);
            }
            for (t, v) in targets.iter().zip(vals) {
                self.assign(t, v, scope)?;
            }
            return Ok(());
        }
        let Some(target) = targets.first() else {
            return Ok(());
        };
        let mut v = if capture || values.kind() != K::Nodes {
            self.eval(values, scope)?
        } else {
            match values.children().first() {
                Some((_, v)) => self.eval(v, scope)?,
                None => Value::Null,
            }
        };
        if safe && !capture {
            let s = php::to_php_string(&self.access(), &v).map_err(Error::from)?;
            v = if s.is_empty() {
                Value::str("")
            } else {
                Value::Markup(std::sync::Arc::new(Markup::new(s)))
            };
        }
        self.assign(target, v, scope)
    }

    fn exec_with(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        let only = node.flag("only");
        let parent = scope.ctx.clone();
        if let Some(v) = node.node("variables") {
            let val = self.eval(v, scope)?;
            let vars = match &val {
                Value::Array(a) => Some((**a).clone()),
                Value::Object(o) => self.access().iterate(&**o).map(|pairs| {
                    let mut a = crate::value::Array::new();
                    for (k, v) in pairs {
                        if let Some(k) = crate::value::Key::from_value(&k) {
                            a.insert(k, v);
                        }
                    }
                    a
                }),
                _ => None,
            };
            let Some(vars) = vars else {
                return Err(self.runtime_error(
                    scope,
                    "Variables passed to the \"with\" tag must be a mapping.",
                    v.line(),
                ));
            };
            // `$context = $vars + ($only ? [] : $context); $context += globals;`
            let mut inner = vars;
            if !only {
                for (k, val) in parent.iter() {
                    if !inner.contains_key(k) {
                        inner.insert(k.clone(), val.clone());
                    }
                }
            }
            for (k, val) in self.env.globals().iter() {
                if !inner.contains_key(k) {
                    inner.insert(k.clone(), val.clone());
                }
            }
            scope.ctx = Arc::new(inner);
        }
        let r = match node.node("body") {
            Some(b) => self.exec(b, scope),
            None => Ok(()),
        };
        scope.ctx = parent;
        r
    }

    fn exec_deprecated(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        let Some(expr) = node.node("expr") else {
            return Ok(());
        };
        let v = self.eval(expr, scope)?;
        let msg = php::to_php_string(&self.access(), &v).map_err(Error::from)?;
        let full = format!(
            "{msg} in \"{}\" at line {}.",
            scope.tpl.source.name(),
            node.line()
        );
        let mut part = |this: &mut Self, name: &str| -> Result<String, Error> {
            match node.node(name) {
                Some(n) => {
                    let v = this.eval(n, scope)?;
                    php::to_php_string(&this.access(), &v).map_err(Error::from)
                }
                None => Ok(String::new()),
            }
        };
        let pkg = part(self, "package")?;
        let ver = part(self, "version")?;
        self.deprecate(crate::deprecation::Deprecation::new(pkg, ver, full));
        Ok(())
    }
}
