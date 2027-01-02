//! The public rendering API of [`Environment`].

use super::interp::Interp;
use super::template::Template;
use super::{Natives, embed, escape_pass, render_sandboxed};
use crate::deprecation::Deprecation;
use crate::env::Environment;
use crate::error::Error;
use crate::loader::Loader;
use crate::source::Source;
use crate::value::{Array, Value};
use std::sync::Arc;

/// The result of a render together with the deprecations it triggered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderOutput {
    /// The rendered text.
    pub output: String,
    /// Deprecations triggered while rendering.
    pub deprecations: Vec<Deprecation>,
}

/// A loaded template bound to its environment (`Twig\TemplateWrapper`).
#[derive(Clone)]
pub struct TemplateRef<'e> {
    pub(crate) env: &'e Environment,
    pub(crate) tpl: Arc<Template>,
}

impl<'e> TemplateRef<'e> {
    /// The template as a value (a `TemplateWrapper`), usable as a context variable.
    pub fn to_value(&self) -> crate::Value {
        super::TemplateObject::value(self.tpl.clone())
    }

    /// The template name.
    pub fn name(&self) -> &str {
        self.tpl.name()
    }

    /// Deprecations triggered while the template was parsed.
    pub fn load_deprecations(&self) -> &[Deprecation] {
        self.tpl.deprecations()
    }

    /// Renders with `context` as the variables (`render()`).
    pub fn render(&self, context: impl AsRef<Array>) -> Result<String, Error> {
        Ok(self.render_detailed(context.as_ref())?.output)
    }

    /// Renders with any `serde::Serialize` map or struct as the context.
    #[cfg(feature = "serde")]
    pub fn render_serialize<T: serde::Serialize + ?Sized>(
        &self,
        context: &T,
    ) -> Result<String, Error> {
        let mut interp = Interp::new(self.env);
        let ctx = self
            .env
            .merge_globals_owned(Array::from_serialize(context)?);
        interp.render(&self.tpl, ctx)
    }

    /// Streams the rendered template to `writer` without buffering the full output.
    pub fn render_to_writer(
        &self,
        context: impl AsRef<Array>,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), Error> {
        let mut interp = Interp::with_writer(self.env, writer);
        let ctx = self.env.merge_globals(context.as_ref());
        interp.render_to_writer(&self.tpl, ctx)
    }

    /// Renders and encodes the output to the environment charset (`options().charset`).
    pub fn render_bytes(&self, context: &Array) -> Result<Vec<u8>, Error> {
        let text = self.render(context)?;
        crate::charset::encode_output_owned(
            self.env.charset_codec(),
            text,
            &self.env.options().charset,
            self.env.core_config().unmappable,
        )
    }

    /// Renders and also returns the deprecations raised.
    pub fn render_detailed(&self, context: &Array) -> Result<RenderOutput, Error> {
        let mut interp = Interp::new(self.env);
        let ctx = self.env.merge_globals(context);
        let output = interp.render(&self.tpl, ctx)?;
        Ok(RenderOutput {
            output,
            deprecations: interp.take_deprecations(),
        })
    }

    /// Like [`render_detailed`](Self::render_detailed), but the deprecations raised before a
    /// failure are returned as well.
    pub fn render_collecting(&self, context: &Array) -> (Result<String, Error>, Vec<Deprecation>) {
        let mut interp = Interp::new(self.env);
        let ctx = self.env.merge_globals(context);
        let output = interp.render(&self.tpl, ctx);
        (output, interp.take_deprecations())
    }

    /// `Template::renderBlock()`.
    pub fn render_block(&self, name: &str, context: &Array) -> Result<String, Error> {
        let mut interp = Interp::new(self.env);
        let ctx = self.env.merge_globals(context);
        interp.render_block(&self.tpl, name, ctx)
    }

    /// `Template::hasBlock()` for the template itself (not its parents).
    pub fn has_block(&self, name: &str) -> bool {
        self.tpl.has_block_own(name)
    }

    /// The names of the blocks the template defines.
    pub fn block_names(&self) -> Vec<String> {
        self.tpl.block_names()
    }
}

impl Environment {
    /// Sets the loader (`setLoader()`); drops cached templates.
    pub fn set_loader(&mut self, loader: impl Loader + 'static) {
        self.loader = Some(Arc::new(loader));
        self.clear_cache();
    }

    /// Forgets all loaded templates.
    pub fn clear_cache(&self) {
        self.cache.clear();
    }

    /// A snapshot of the template cache: entries, estimated bytes and, with
    /// `template_cache_limit` set, hit/miss/eviction counters.
    pub fn cache_stats(&self) -> crate::env::CacheStats {
        self.cache.stats()
    }

    /// `EscaperRuntime::setEscaper()`: defines a custom strategy for the `escape` filter.
    pub fn set_escaper(
        &mut self,
        strategy: &str,
        escaper: impl Fn(&str, &str) -> Result<String, Error> + Send + Sync + 'static,
    ) {
        self.escaper.set_escaper(strategy, Arc::new(escaper));
    }

    /// `EscaperRuntime::addSafeClass()`.
    pub fn add_safe_class(&mut self, class: &str, strategies: &[&str]) {
        self.escaper.add_safe_class(class, strategies);
    }

    /// The escaper's custom escapers and safe classes.
    pub fn escaper_runtime(&self) -> &crate::escaper::EscaperRuntime {
        &self.escaper
    }

    /// `Environment::addGlobal()`.
    pub fn add_global(&mut self, name: &str, value: Value) {
        self.globals.insert_str(name, value);
        self.reset_globals();
    }

    /// `Environment::getGlobals()`: extension globals (cached), overridden by [`add_global`](Self::add_global).
    pub fn globals(&self) -> Arc<Array> {
        if let Some(g) = self.merged_globals.lock().ok().and_then(|g| g.clone()) {
            return g;
        }
        let mut merged = Array::new();
        for ext in self.extension_set().extensions() {
            for (name, value) in ext.globals() {
                merged.insert_str(&name, value);
            }
        }
        for (k, v) in self.globals.iter() {
            merged.insert(k.clone(), v.clone());
        }
        let merged = Arc::new(merged);
        if let Ok(mut g) = self.merged_globals.lock() {
            *g = Some(merged.clone());
        }
        merged
    }

    /// `Environment::resetGlobals()`: forgets the cached extension globals so that the next
    /// render asks the extensions again (for per-request values).
    pub fn reset_globals(&self) {
        if let Ok(mut g) = self.merged_globals.lock() {
            *g = None;
        }
    }

    /// Registers a constant for `constant('NAME')`.
    pub fn add_constant(&mut self, name: &str, value: Value) {
        self.constants.insert(name.to_owned(), value);
    }

    pub(crate) fn constant(&self, name: &str) -> Option<Value> {
        if let Some(v) = self.constants.get(name) {
            return Some(v.clone());
        }
        Some(match name {
            "PHP_INT_MAX" => Value::Int(i64::MAX),
            "PHP_INT_MIN" => Value::Int(i64::MIN),
            "PHP_INT_SIZE" => Value::Int(8),
            "PHP_FLOAT_EPSILON" => Value::Float(f64::EPSILON),
            "PHP_FLOAT_MAX" => Value::Float(f64::MAX),
            "PHP_FLOAT_MIN" => Value::Float(f64::MIN_POSITIVE),
            "INF" => Value::Float(f64::INFINITY),
            "NAN" => Value::Float(f64::NAN),
            "PHP_EOL" => Value::str("\n"),
            "M_PI" => Value::Float(std::f64::consts::PI),
            "E_ALL" => Value::Int(30719),
            "E_ERROR" => Value::Int(1),
            "E_WARNING" => Value::Int(2),
            "E_NOTICE" => Value::Int(8),
            "E_DEPRECATED" => Value::Int(8192),
            "DATE_W3C" | "DATE_ATOM" => Value::str("Y-m-d\\TH:i:sP"),
            "DATE_ISO8601" => Value::str("Y-m-d\\TH:i:sO"),
            "DATE_RFC2822" => Value::str("D, d M Y H:i:s O"),
            "ArrayObject::ARRAY_AS_PROPS" => Value::Int(2),
            "ArrayObject::STD_PROP_LIST" => Value::Int(1),
            "JSON_PRETTY_PRINT" => Value::Int(128),
            "JSON_UNESCAPED_SLASHES" => Value::Int(64),
            "JSON_UNESCAPED_UNICODE" => Value::Int(256),
            "JSON_HEX_TAG" => Value::Int(1),
            "JSON_HEX_QUOT" => Value::Int(8),
            _ => return None,
        })
    }

    /// Default `number_format` arguments (decimals, point, thousands separator).
    pub fn number_format_defaults(&self) -> (i64, String, String) {
        self.core.number_format.clone()
    }

    /// The registered Rust implementations of filters, functions and tests.
    pub fn natives(&self) -> &Natives {
        &self.natives
    }

    /// Registers runtime implementations (filters, functions, tests).
    pub fn natives_mut(&mut self) -> &mut Natives {
        &mut self.natives
    }

    pub(crate) fn merge_globals(&self, context: &Array) -> Array {
        // `$context + $globals`: the context keeps its order, missing globals follow.
        let globals = self.globals();
        if globals.is_empty() {
            return context.clone();
        }
        let mut ctx = context.clone();
        for (k, v) in globals.iter() {
            if !ctx.contains_key(k) {
                ctx.insert(k.clone(), v.clone());
            }
        }
        ctx
    }

    /// Merges globals into an owned context without cloning it when there are no globals.
    pub(crate) fn merge_globals_owned(&self, mut context: Array) -> Array {
        let globals = self.globals();
        if globals.is_empty() {
            return context;
        }
        for (k, v) in globals.iter() {
            if !context.contains_key(k) {
                context.insert(k.clone(), v.clone());
            }
        }
        context
    }

    /// The raw code of a template (`source()` function).
    pub fn template_source(&self, name: &str) -> Result<String, Error> {
        match &self.loader {
            Some(l) => Ok(l.source(name)?.code().to_owned()),
            None => Err(Error::loader(format!(
                "Template \"{name}\" is not defined."
            ))),
        }
    }

    /// Whether the loader has a template `name`. With `auto_reload` the loader looks again
    /// instead of answering from its lookup cache.
    pub fn template_exists(&self, name: &str) -> bool {
        self.refresh_loader();
        self.loader_has(name)
    }

    /// [`template_exists`](Self::template_exists) for lookups inside a render, which use the
    /// loader's caches as they are.
    pub(crate) fn loader_has(&self, name: &str) -> bool {
        self.loader.as_ref().is_some_and(|l| l.exists(name))
    }

    /// Loads (parses) a template through the loader, with an in-memory cache.
    /// With `auto_reload` a cache hit first asks the loader whether the template changed, and
    /// the loader looks the name up again instead of answering from its lookup cache.
    pub fn load_template(&self, name: &str) -> Result<Arc<Template>, Error> {
        self.refresh_loader();
        self.load_template_checked(name, self.options().auto_reload)
    }

    /// [`load_template`](Self::load_template) where `check_fresh` says whether a cache hit is
    /// validated with `Loader::is_fresh` (only meaningful with `auto_reload`).
    pub(crate) fn load_template_checked(
        &self,
        name: &str,
        check_fresh: bool,
    ) -> Result<Arc<Template>, Error> {
        let fresh = |at| self.reload_is_fresh(name, at);
        let check: Option<&dyn Fn(i64) -> bool> = check_fresh.then_some(&fresh);
        self.cache.get_or_load(name, check, || {
            let Some(loader) = &self.loader else {
                return Err(Error::loader(format!(
                    "Template \"{name}\" is not defined."
                )));
            };
            let loaded_at = crate::env::reload::now_secs();
            let source = loader.source(name)?;
            Ok((self.compile(source)?, loaded_at))
        })
    }

    /// Parses `source` and applies the escaper.
    pub(crate) fn compile(&self, source: Source) -> Result<Arc<Template>, Error> {
        let module = self.parse(&source)?;
        let deprecations = module.deprecations().to_vec();
        let name = source.name().to_owned();
        crate::ext::core::check_enum_calls(self, module.node(), &source)?;
        let mut node = escape_pass::apply(self, module.into_node(), &name);
        render_sandboxed::finalize(&mut node, &source)?;
        let mut embedded = Vec::new();
        embed::collect_embedded(&mut node, &mut embedded);
        let embedded = embedded
            .into_iter()
            .map(|(i, n)| (i, escape_pass::apply(self, n, &name)))
            .collect();
        Ok(embed::build(source, node, deprecations, embedded))
    }

    /// Compiles a template named `t.twig` (for tests of compile-time checks).
    #[cfg(test)]
    pub(crate) fn compile_for_test(&self, code: &str) -> Result<Arc<Template>, Error> {
        self.compile(Source::new(code, "t.twig"))
    }

    /// `Environment::load()`.
    pub fn load(&self, name: &str) -> Result<TemplateRef<'_>, Error> {
        Ok(TemplateRef {
            env: self,
            tpl: self.load_template(name)?,
        })
    }

    /// `Environment::createTemplate()`: a template from a string.
    pub fn create_template(&self, code: &str) -> Result<TemplateRef<'_>, Error> {
        self.create_template_named(code, None)
    }

    /// Compiles `code` as a template called `name` (`createTemplate()`).
    pub fn create_template_named(
        &self,
        code: &str,
        name: Option<&str>,
    ) -> Result<TemplateRef<'_>, Error> {
        Ok(TemplateRef {
            env: self,
            tpl: self.create_template_arc(code, name)?,
        })
    }

    /// `createTemplate()`: the name embeds the `xxh128` hash of the code, like PHP.
    pub(crate) fn create_template_arc(
        &self,
        code: &str,
        name: Option<&str>,
    ) -> Result<Arc<Template>, Error> {
        let hash = format!("{:032x}", crate::hash::xxh3::xxh3_128(code.as_bytes()));
        let name = match name {
            Some(n) => format!("{n} (string template {hash})"),
            None => format!("__string_template__{hash}"),
        };
        self.cache.get_or_load(&name, None, || {
            Ok((self.compile(Source::new(code, name.clone()))?, 0))
        })
    }

    /// `Environment::render()` followed by encoding to the environment charset.
    pub fn render_bytes(&self, name: &str, context: &Array) -> Result<Vec<u8>, Error> {
        self.load(name)?.render_bytes(context)
    }

    /// Renders template `name` with any `serde::Serialize` map or struct as the context.
    #[cfg(feature = "serde")]
    pub fn render_serialize<T: serde::Serialize + ?Sized>(
        &self,
        name: &str,
        context: &T,
    ) -> Result<String, Error> {
        self.load(name)?.render_serialize(context)
    }

    /// `Environment::render()`.
    pub fn render(&self, name: &str, context: impl AsRef<Array>) -> Result<String, Error> {
        self.load(name)?.render(context)
    }

    /// Streams template output to `writer` without buffering the full document.
    pub fn render_to_writer(
        &self,
        name: &str,
        context: impl AsRef<Array>,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), Error> {
        self.load(name)?.render_to_writer(context, writer)
    }
}
