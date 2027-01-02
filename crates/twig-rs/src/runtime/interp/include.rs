//! `{% include %}` and the `include()` / `source()` functions.

use super::Interp;
use crate::ast::Node;
use crate::error::{Error, ErrorKind};
use crate::runtime::scope::Scope;
use crate::runtime::template::Template;
use crate::value::{Array, Value, php};
use std::sync::Arc;

impl Interp<'_> {
    /// `Environment::resolveTemplate()`: a name, or the first existing name of a list.
    pub(crate) fn resolve_template(
        &mut self,
        names: &Value,
        scope: &Scope,
        line: usize,
    ) -> Result<Arc<Template>, Error> {
        if let Some(t) = crate::runtime::TemplateObject::unwrap(names) {
            return Ok(t);
        }
        let acc = self.access();
        let Value::Array(list) = names else {
            let name = php::to_php_string(&acc, names).map_err(Error::from)?;
            return self.load_for(&name, scope, line);
        };
        let count = list.len();
        let mut tried = Vec::new();
        for v in list.values() {
            if let Some(t) = crate::runtime::TemplateObject::unwrap(v) {
                return Ok(t);
            }
            let name = php::to_php_string(&acc, v).map_err(Error::from)?;
            let resolved = self.resolve_for(&name, scope, line)?.into_owned();
            if count != 1 && !self.env.loader_has(&resolved) {
                tried.push(resolved);
                continue;
            }
            return self.load_resolved(&resolved, &name, scope, line);
        }
        Err(Error::new(
            ErrorKind::Loader,
            format!(
                "Unable to find one of the following templates: \"{}\".",
                tried.join("\", \"")
            ),
        )
        .in_source(&scope.tpl.source)
        .at_line(line))
    }

    /// Renders `names` with `variables` (merged over `context` unless `only`) into the output.
    pub(crate) fn include_into_output(
        &mut self,
        names: &Value,
        variables: Option<Arc<Array>>,
        only: bool,
        ignore_missing: bool,
        scope: &mut Scope,
        line: usize,
    ) -> Result<(), Error> {
        let tpl = match self.resolve_template(names, scope, line) {
            Ok(t) => t,
            Err(e) if ignore_missing && e.kind() == ErrorKind::Loader => return Ok(()),
            Err(e) => return Err(e),
        };
        self.display_included(&tpl, variables, only, scope, line)
    }

    /// `$tpl->unwrap()->yield($context | merge($context, $variables) | $variables)`.
    pub(crate) fn display_included(
        &mut self,
        tpl: &Arc<Template>,
        variables: Option<Arc<Array>>,
        only: bool,
        scope: &Scope,
        line: usize,
    ) -> Result<(), Error> {
        let mut ctx = if only {
            // The `with` array itself becomes the context (copy-on-write if it is changed).
            variables.unwrap_or_else(crate::runtime::scope::empty_array)
        } else {
            let mut ctx = scope.ctx.clone();
            if let Some(v) = variables {
                let c = Arc::make_mut(&mut ctx);
                for (k, val) in v.iter() {
                    c.insert(k.clone(), val.clone());
                }
            }
            ctx
        };
        if !self.env.globals().is_empty() {
            let c = Arc::make_mut(&mut ctx);
            for (k, val) in self.env.globals().iter() {
                if !c.contains_key(k) {
                    c.insert(k.clone(), val.clone());
                }
            }
        }
        let mut inner = Scope::new(ctx, tpl.clone());
        self.line = line;
        self.display(tpl, &mut inner, crate::runtime::scope::empty_blocks())
    }

    /// `{% include expr [with vars] [only] [ignore missing] %}`.
    pub(crate) fn exec_include(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        let Some(expr) = node.node("expr") else {
            return Ok(());
        };
        self.line = node.line();
        let names = self.eval(expr, scope)?;
        let variables = self.include_variables(node, scope)?;
        self.include_into_output(
            &names,
            variables,
            node.flag("only"),
            node.flag("ignore_missing"),
            scope,
            node.line(),
        )
    }

    /// The `with` variables of an `include` or `embed` tag.
    pub(crate) fn include_variables(
        &mut self,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Option<Arc<Array>>, Error> {
        Ok(match node.node("variables") {
            Some(v) => match self.eval(v, scope)? {
                Value::Array(a) => Some(a),
                Value::Object(o) => {
                    let mut a = Array::new();
                    for (k, v) in self.access().iterate(&*o).unwrap_or_default() {
                        if let Some(k) = crate::value::Key::from_value(&k) {
                            a.insert(k, v);
                        }
                    }
                    Some(Arc::new(a))
                }
                other => {
                    // The tag compiles to `twig_array_merge($context, <variables>)`.
                    return Err(self.runtime_error(
                        scope,
                        format!(
                            "The \"merge\" filter expects a sequence or a mapping, got \"{}\" for argument 2.",
                            other.type_name()
                        ),
                        node.line(),
                    ));
                }
            },
            None => None,
        })
    }
}

impl Interp<'_> {
    /// `{% embed %}`: displays the template compiled for the tag with the usual include context.
    pub(crate) fn exec_embed(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        let index = node.attr("index").and_then(crate::ast::Attr::as_int);
        let Some(tpl) = index.and_then(|i| scope.tpl.embedded_template(i)) else {
            return Err(self.runtime_error(
                scope,
                "Embedded template is not available.",
                node.line(),
            ));
        };
        if node.flag("ignore_missing") {
            // `$tpl->getParent($context)` inside the `try` that ignores a `LoaderError`.
            let ctx = scope.ctx.clone();
            match self.parent_namespace(&tpl, &ctx) {
                Err(e) if e.kind() == ErrorKind::Loader => return Ok(()),
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
        let variables = self.include_variables(node, scope)?;
        self.display_included(&tpl, variables, node.flag("only"), scope, node.line())
    }
}
