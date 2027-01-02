//! Template inheritance: blocks, `parent()` and `extends`.

use super::Interp;
use crate::ast::Node;
use crate::error::{Error, ErrorKind};
use crate::runtime::scope::{BlockOwner, BlockTable, Scope};
use crate::runtime::template::Template;
use crate::value::{Value, php};
use std::sync::Arc;

impl Interp<'_> {
    /// The canonical name of `name` requested by the current template (see
    /// `Environment::resolve_template_name`), with errors attributed to the caller.
    pub(crate) fn resolve_for<'n>(
        &self,
        name: &'n str,
        scope: &Scope,
        line: usize,
    ) -> Result<std::borrow::Cow<'n, str>, Error> {
        self.env
            .resolve_template_name(scope.tpl.name(), name)
            .map_err(|e| e.in_source(&scope.tpl.source).at_line(line))
    }

    /// Loads a template, attributing loader errors to the template and line of the caller.
    /// `name` is resolved against the requesting template first (`relative_template_names`).
    pub(crate) fn load_for(
        &mut self,
        name: &str,
        scope: &Scope,
        line: usize,
    ) -> Result<Arc<Template>, Error> {
        let resolved = self.resolve_for(name, scope, line)?;
        self.load_resolved(&resolved, name, scope, line)
    }

    /// Loads the already canonical `resolved` name that was requested as `requested`.
    pub(crate) fn load_resolved(
        &mut self,
        resolved: &str,
        requested: &str,
        scope: &Scope,
        line: usize,
    ) -> Result<Arc<Template>, Error> {
        let check = self.env.options().auto_reload && self.fresh_seen.insert(resolved.to_owned());
        self.env
            .load_template_checked(resolved, check)
            .map_err(|mut e| {
                if matches!(e.kind(), ErrorKind::Loader) && e.template_name().is_none() {
                    if resolved != requested {
                        e = Error::loader(format!(
                            "{} (requested as \"{requested}\" from \"{}\")",
                            e.raw_message().trim_end_matches('.'),
                            scope.tpl.name()
                        ));
                    }
                    e.set_source(Some(&scope.tpl.source));
                    e.set_template_line(Some(line));
                }
                e
            })
    }

    fn template_arg(
        &mut self,
        value: &Value,
        scope: &Scope,
        line: usize,
    ) -> Result<Arc<Template>, Error> {
        if let Some(t) = super::super::TemplateObject::unwrap(value) {
            return Ok(t);
        }
        let name = php::to_php_string(&self.access(), value).map_err(Error::from)?;
        self.load_for(&name, scope, line)
    }

    /// Evaluates the `extends` expression into a template.
    pub(crate) fn resolve_parent(
        &mut self,
        expr: &Node,
        scope: &mut Scope,
    ) -> Result<Arc<Template>, Error> {
        self.line = expr.line();
        // `getParent()` re-runs the security check unless the constant parent is already loaded.
        if !(expr.kind() == crate::ast::NodeKind::ConstantExpression
            && self.warm_parents.contains(&scope.tpl.id))
        {
            let tpl = scope.tpl.clone();
            self.ensure_security_checked(&tpl)?;
        }
        let v = self.eval(expr, scope)?;
        self.resolve_template(&v, scope, expr.line())
    }

    /// The blocks a template brings: those of its `use` tags (aliased as requested), then its own.
    /// Returns `(traits, all, aliases)` like `$this->traits`, `$this->blocks`, `$this->traitAliases`.
    pub(crate) fn template_blocks(&mut self, tpl: &Arc<Template>) -> Result<Resolved, Error> {
        self.template_blocks_inner(tpl, &mut Vec::new())
    }
    fn template_own_blocks(&mut self, tpl: &Arc<Template>) -> Arc<BlockTable> {
        if let Some(blocks) = self.own_block_tables.get(&tpl.id) {
            return blocks.clone();
        }
        let names = tpl.block_names();
        let mut blocks = BlockTable::with_capacity(names.len());
        for name in names {
            blocks.insert(
                name.clone(),
                BlockOwner {
                    tpl: tpl.clone(),
                    block: name,
                },
            );
        }
        let blocks = Arc::new(blocks);
        self.own_block_tables.insert(tpl.id, blocks.clone());
        blocks
    }

    fn template_blocks_inner(
        &mut self,
        tpl: &Arc<Template>,
        seen: &mut Vec<u64>,
    ) -> Result<Resolved, Error> {
        self.ensure_traits_allowed(tpl)?;
        if seen.contains(&tpl.id) {
            let scope = Scope::new(crate::value::Array::new(), tpl.clone());
            return Err(self.runtime_error(
                &scope,
                format!(
                    "Circular trait inheritance detected in template \"{}\".",
                    tpl.name()
                ),
                0,
            ));
        }
        seen.push(tpl.id);

        let mut traits = BlockTable::new();
        let mut aliases: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for spec in tpl.traits() {
            let Some(texpr) = spec.node("template") else {
                continue;
            };
            let mut sc = Scope::new(crate::value::Array::new(), tpl.clone());
            let nv = self.eval(texpr, &mut sc)?;
            let name = php::to_php_string(&self.access(), &nv).map_err(Error::from)?;
            let line = texpr.line();
            let used = self.load_for(&name, &sc, line)?;
            if !used.traitable() {
                return Err(self.runtime_error(
                    &sc,
                    format!("Template \"{name}\" cannot be used as a trait."),
                    line,
                ));
            }
            let mut blocks = self
                .template_blocks_inner(&used, seen)?
                .all
                .as_ref()
                .clone();
            if let Some(targets) = spec.node("targets") {
                for (key, alias_node) in targets.children() {
                    let Some(entry) = blocks.get(key.as_str()).cloned() else {
                        return Err(self.runtime_error(
                            &sc,
                            format!("Block \"{key}\" is not defined in trait \"{name}\"."),
                            line,
                        ));
                    };
                    let alias_value = self.eval(alias_node, &mut sc)?;
                    let alias =
                        php::to_php_string(&self.access(), &alias_value).map_err(Error::from)?;
                    // `$blocks[alias] = $blocks[key]; unset($blocks[key]);` (so alias == key drops it)
                    blocks.insert(alias.clone(), entry);
                    blocks.remove(key.as_str());
                    aliases.insert(alias, key.clone());
                }
            }
            traits.extend(blocks);
        }
        let own = self.template_own_blocks(tpl);
        let all = if traits.is_empty() {
            own
        } else {
            let mut all = traits.clone();
            all.extend(
                own.iter()
                    .map(|(name, owner)| (name.clone(), owner.clone())),
            );
            Arc::new(all)
        };
        seen.pop();
        Ok(Resolved {
            traits,
            all,
            aliases,
        })
    }

    /// The template's blocks (traits first, then its own) in definition order.
    pub(crate) fn ordered_blocks(
        &mut self,
        tpl: &Arc<Template>,
    ) -> Result<Vec<(String, BlockOwner)>, Error> {
        let resolved = self.template_blocks(tpl)?;
        let mut names: Vec<String> = resolved.traits.keys().cloned().collect();
        names.sort();
        for n in tpl.block_names() {
            if !names.contains(&n) {
                names.push(n);
            }
        }
        Ok(names
            .into_iter()
            .filter_map(|n| resolved.all.get(&n).cloned().map(|o| (n, o)))
            .collect())
    }

    /// `getParent($context)`: the parent template, if any.
    pub(crate) fn parent_of(
        &mut self,
        tpl: &Arc<Template>,
        ctx: &crate::value::Array,
    ) -> Result<Option<Arc<Template>>, Error> {
        let Some(expr) = tpl.parent_node() else {
            return Ok(None);
        };
        let mut scope = Scope::new(ctx.clone(), tpl.clone());
        scope.macros = self.macros_of(tpl);
        self.resolve_parent(expr, &mut scope).map(Some)
    }

    /// `Template::yieldBlock()`.
    pub(crate) fn yield_block(
        &mut self,
        tpl: &Arc<Template>,
        name: &str,
        scope: &mut Scope,
        blocks: &Arc<BlockTable>,
        use_blocks: bool,
        template_context: Option<&Arc<Template>>,
    ) -> Result<(), Error> {
        self.yield_block_inner(
            tpl,
            name,
            scope,
            blocks,
            use_blocks,
            template_context,
            &mut Vec::new(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn yield_block_inner(
        &mut self,
        tpl: &Arc<Template>,
        name: &str,
        scope: &mut Scope,
        blocks: &Arc<BlockTable>,
        use_blocks: bool,
        template_context: Option<&Arc<Template>>,
        seen: &mut Vec<u64>,
    ) -> Result<(), Error> {
        if seen.contains(&tpl.id) {
            let sc = Scope::new(crate::value::Array::new(), tpl.clone());
            return Err(self.runtime_error(
                &sc,
                format!(
                    "Circular template inheritance detected in template \"{}\".",
                    tpl.name()
                ),
                self.line,
            ));
        }
        seen.push(tpl.id);
        let line = self.line;
        let own = self.template_blocks(tpl)?;
        let (owner, blocks) = if use_blocks && blocks.contains_key(name) {
            (blocks.get(name).cloned(), blocks.clone())
        } else if let Some(o) = own.all.get(name) {
            let mut merged = own.all.as_ref().clone();
            merged.extend(blocks.iter().map(|(k, v)| (k.clone(), v.clone())));
            (Some(o.clone()), Arc::new(merged))
        } else {
            (None, blocks.clone())
        };
        if let Some(owner) = owner {
            self.ensure_security_checked(&owner.tpl)?;
            let body = owner.tpl.block(&owner.block).and_then(|b| b.node("body"));
            let mut inner = Scope::new(scope.ctx.clone(), owner.tpl.clone());
            inner.locals = scope.locals.clone();
            inner.blocks = blocks;
            inner.macros = self.macros_of(&owner.tpl);
            let r = match body {
                Some(b) => self.exec(b, &mut inner),
                None => Ok(()),
            };
            return r.map_err(|e| self.locate(e, &inner, self.line));
        }
        if let Some(parent_expr) = tpl.parent_node() {
            let mut pscope = Scope::new(scope.ctx.clone(), tpl.clone());
            pscope.macros = self.macros_of(tpl);
            let parent = self.resolve_parent(parent_expr, &mut pscope)?;
            let mut merged = own.all.as_ref().clone();
            merged.extend(blocks.iter().map(|(k, v)| (k.clone(), v.clone())));
            let ctx_tpl = template_context.cloned().unwrap_or_else(|| tpl.clone());
            self.line = line;
            return self.yield_block_inner(
                &parent,
                name,
                scope,
                &Arc::new(merged),
                false,
                Some(&ctx_tpl),
                seen,
            );
        }
        if let Some(b) = blocks.get(name) {
            let sc = Scope::new(crate::value::Array::new(), b.tpl.clone());
            return Err(self.runtime_error(
                &sc,
                format!(
                    "Block \"{name}\" should not call parent() in \"{}\" as the block does not exist in the parent template \"{}\".",
                    b.tpl.name(),
                    tpl.name()
                ),
                line,
            ));
        }
        let ctx_tpl = template_context.cloned().unwrap_or_else(|| tpl.clone());
        // The line is only known when the failing template is the one that made the call.
        let line = if ctx_tpl.name() == scope.tpl.name() {
            line
        } else {
            0
        };
        let sc = Scope::new(crate::value::Array::new(), ctx_tpl);
        Err(self.runtime_error(
            &sc,
            format!(
                "Block \"{name}\" on template \"{}\" does not exist.",
                tpl.name()
            ),
            line,
        ))
    }

    /// `{% block name %}` and `block('name')` in the current template.
    pub(crate) fn display_block(
        &mut self,
        name: &str,
        scope: &mut Scope,
        use_blocks: bool,
    ) -> Result<(), Error> {
        let tpl = scope.tpl.clone();
        let blocks = scope.blocks.clone();
        self.yield_block(&tpl, name, scope, &blocks, use_blocks, None)
    }

    /// `parent()` (`Template::yieldParentBlock()`).
    pub(crate) fn display_parent_block(
        &mut self,
        name: &str,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let tpl = scope.tpl.clone();
        let blocks = scope.blocks.clone();
        let line = self.line;
        let own = self.template_blocks(&tpl)?;
        if let Some(t) = own.traits.get(name) {
            let alias = own
                .aliases
                .get(name)
                .map_or(name, String::as_str)
                .to_owned();
            let owner = t.tpl.clone();
            let ((), text) =
                self.capture(|this| this.yield_block(&owner, &alias, scope, &blocks, false, None))?;
            return Ok(Value::from(text));
        }
        let Some(parent_expr) = tpl.parent_node() else {
            return Err(self.runtime_error(
                scope,
                format!("The template has no parent and no traits defining the \"{name}\" block."),
                line,
            ));
        };
        let mut pscope = Scope::new(scope.ctx.clone(), tpl.clone());
        pscope.macros = self.macros_of(&tpl);
        let parent = self.resolve_parent(parent_expr, &mut pscope)?;
        self.line = line;
        let ((), text) =
            self.capture(|this| this.yield_block(&parent, name, scope, &blocks, false, None))?;
        Ok(Value::from(text))
    }

    pub(crate) fn has_block(
        &mut self,
        name: &str,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<bool, Error> {
        if let Some(t) = node.node("template") {
            let tv = self.eval(t, scope)?;
            let tpl = self.template_arg(&tv, scope, node.line())?;
            return self.template_has_block(&tpl, name);
        }
        if scope.blocks.contains_key(name) {
            return Ok(true);
        }
        let tpl = scope.tpl.clone();
        self.template_has_block(&tpl, name)
    }

    fn template_has_block(&mut self, tpl: &Arc<Template>, name: &str) -> Result<bool, Error> {
        let mut cur = tpl.clone();
        let mut seen = Vec::new();
        loop {
            if seen.contains(&cur.id) {
                let scope = Scope::new(crate::value::Array::new(), cur.clone());
                return Err(self.runtime_error(
                    &scope,
                    format!(
                        "Circular template inheritance detected in template \"{}\".",
                        cur.name()
                    ),
                    0,
                ));
            }
            seen.push(cur.id);
            if self.template_blocks(&cur)?.all.contains_key(name) {
                return Ok(true);
            }
            let Some(pe) = cur.parent_node().cloned() else {
                return Ok(false);
            };
            let mut sc = Scope::new(crate::value::Array::new(), cur.clone());
            cur = self.resolve_parent(&pe, &mut sc)?;
        }
    }

    /// `block('name')` and `block('name', template)`.
    pub(crate) fn eval_block_reference(
        &mut self,
        node: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        self.line = node.line();
        let Some(n) = node.node("name") else {
            return Ok(Value::Null);
        };
        let nv = self.eval(n, scope)?;
        let name = php::to_php_string(&self.access(), &nv).map_err(Error::from)?;
        if let Some(t) = node.node("template") {
            let tv = self.eval(t, scope)?;
            let tpl = self.template_arg(&tv, scope, node.line())?;
            let blocks = Arc::new(BlockTable::new());
            let ((), text) =
                self.capture(|this| this.yield_block(&tpl, &name, scope, &blocks, false, None))?;
            return Ok(Value::from(text));
        }
        let ((), text) = self.capture(|this| this.display_block(&name, scope, true))?;
        Ok(Value::from(text))
    }
}

pub(crate) struct Resolved {
    pub traits: BlockTable,
    pub all: Arc<BlockTable>,
    pub aliases: std::collections::HashMap<String, String>,
}
