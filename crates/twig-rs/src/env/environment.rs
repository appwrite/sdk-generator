use super::callable::{Filter, Function, Test};
use super::extension::Extension;
use super::module::Module;
use super::registry::{
    ExtensionSet, UndefinedFilter, UndefinedFunction, UndefinedTag, UndefinedTest, match_wildcard,
};
use crate::ast::NodeVisitor;
use crate::error::Error;
use crate::lexer::{Lexer, LexerOptions, OperatorSet};
use crate::loader::Loader;
use crate::parser::Parser;
use crate::parser::operators::ExpressionParsers;
use crate::parser::tags::TokenParser;
use crate::runtime::Natives;
use crate::source::Source;
use crate::sync::MaybeSendSync;
use crate::token::TokenStream;
use crate::value::{Array, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::{Arc, OnceLock};

/// The automatic escaping strategy (`autoescape` option).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Autoescape {
    /// No automatic escaping.
    Off,
    /// A fixed strategy such as `html` or `js`.
    Strategy(String),
    /// Choose the strategy from the template name extension.
    Name,
    /// Choose the strategy with a callback taking the template name (`None` disables escaping).
    Callback(StrategyCallback),
}

/// The callable form of the `autoescape` option.
#[derive(Clone)]
pub struct StrategyCallback(Arc<StrategyFn>);

#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
type StrategyFn = dyn Fn(&str) -> Option<String> + Send + Sync;
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
type StrategyFn = dyn Fn(&str) -> Option<String>;

impl StrategyCallback {
    /// Wraps `f`, which maps a template name to a strategy name (or `None` for no escaping).
    pub fn new(f: impl Fn(&str) -> Option<String> + MaybeSendSync + 'static) -> Self {
        Self(Arc::new(f))
    }

    /// The strategy for `template_name`.
    pub fn call(&self, template_name: &str) -> Option<String> {
        (self.0)(template_name)
    }
}

impl std::fmt::Debug for StrategyCallback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("StrategyCallback")
    }
}

impl PartialEq for StrategyCallback {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for StrategyCallback {}

/// Environment options (`Environment::__construct()`).
#[derive(Debug, Clone, PartialEq)]
pub struct EnvironmentOptions {
    /// Enables debug features such as `dump()` (`debug`).
    pub debug: bool,
    /// The output charset (`charset`, default `UTF-8`).
    pub charset: String,
    /// Raise an error on undefined variables (`strict_variables`).
    pub strict_variables: bool,
    /// The automatic escaping mode (`autoescape`).
    pub autoescape: Autoescape,
    /// Bit set of enabled optimizations (`optimizations`; `-1` is all).
    pub optimizations: i32,
    /// Byte budget of the template cache (`None`: unlimited); approximate, see `docs/template-cache.md`.
    pub template_cache_limit: Option<super::cache::CacheLimit>,
    /// Resolve `./x` and `../x` against the requesting template (default `false`).
    pub relative_template_names: bool,
    /// Re-parse a cached template when `Loader::is_fresh` reports a change (default `false`).
    pub auto_reload: bool,
}

impl Default for EnvironmentOptions {
    fn default() -> Self {
        Self {
            debug: false,
            charset: "UTF-8".to_owned(),
            strict_variables: false,
            autoescape: Autoescape::Strategy("html".to_owned()),
            optimizations: -1,
            template_cache_limit: None,
            relative_template_names: false,
            auto_reload: false,
        }
    }
}

/// Holds the options and the registry of tags, filters, functions, tests and operators.
///
/// # Configure first, then share
///
/// Registration methods take `&mut self`; rendering takes `&self` and the environment is
/// `Send + Sync`. Configure a plain `Environment`, then wrap it in an `Arc` to share it.
///
/// ```
/// use std::sync::Arc;
/// use twig_rs::{context, Environment, Value};
/// use twig_rs::loader::ArrayLoader;
///
/// let mut env = Environment::new();
/// env.set_loader(ArrayLoader::with_templates([("t", "{{ site }}: {{ n }}")]));
/// env.add_global("site", Value::str("docs"));
/// let env = Arc::new(env); // from here on: render only
/// assert_eq!(env.render("t", context! { "n" => 1 })?, "docs: 1");
/// # Ok::<(), twig_rs::Error>(())
/// ```
pub struct Environment {
    options: EnvironmentOptions,
    set: ExtensionSet,
    lexer_options: LexerOptions,
    lexer: OnceLock<Lexer>,
    pub(crate) loader: Option<Arc<dyn Loader>>,
    pub(crate) cache: super::cache::TemplateCache,
    pub(crate) natives: Natives,
    pub(crate) globals: Array,
    /// Extension globals merged with `globals`, computed on first use.
    pub(crate) merged_globals: Mutex<Option<Arc<Array>>>,
    pub(crate) constants: HashMap<String, Value>,
    pub(crate) charset_codec: Option<Arc<dyn crate::charset::CharsetCodec>>,
    pub(crate) escaper: crate::escaper::EscaperRuntime,
    pub(crate) core: super::core_config::CoreConfig,
    pub(crate) sandbox: Option<crate::sandbox::SandboxConfig>,
    pub(crate) sandbox_runtime: Option<Arc<dyn crate::sandbox::SandboxRuntime>>,
}

impl Default for Environment {
    fn default() -> Self {
        Self::new()
    }
}

impl Environment {
    /// The Twig version this engine is compatible with (`Environment::VERSION`).
    pub const VERSION: &'static str = "3.32.1";
    /// `Environment::VERSION_ID`: `MAJOR * 10000 + MINOR * 100 + RELEASE`.
    pub const VERSION_ID: u32 = 33_201;
    /// `Environment::MAJOR_VERSION`.
    pub const MAJOR_VERSION: u32 = 3;
    /// `Environment::MINOR_VERSION`.
    pub const MINOR_VERSION: u32 = 32;
    /// `Environment::RELEASE_VERSION`.
    pub const RELEASE_VERSION: u32 = 1;
    /// `Environment::EXTRA_VERSION`: empty for a stable release.
    pub const EXTRA_VERSION: &'static str = "";

    /// An environment with the core extensions and default options.
    pub fn new() -> Self {
        Self::with_options(EnvironmentOptions::default())
    }

    /// An environment with the core, escaper and sandbox extensions and the given options.
    pub fn with_options(options: EnvironmentOptions) -> Self {
        let mut env = Self::empty(options);
        crate::ext::register_defaults(&mut env);
        env
    }

    /// An environment without any extension (not even the core one).
    pub fn empty(options: EnvironmentOptions) -> Self {
        let cache = super::cache::TemplateCache::new(options.template_cache_limit);
        Self {
            options,
            set: ExtensionSet::new(),
            lexer_options: LexerOptions::default(),
            lexer: OnceLock::new(),
            loader: None,
            cache,
            natives: Natives::default(),
            globals: Array::new(),
            merged_globals: Mutex::new(None),
            constants: HashMap::new(),
            escaper: crate::escaper::EscaperRuntime::default(),
            core: super::core_config::CoreConfig::default(),
            sandbox: None,
            sandbox_runtime: None,
            charset_codec: None,
        }
    }

    /// Registers the sandbox `render_sandboxed()` renders through (`SandboxBridgeRuntime`).
    pub fn set_sandbox_runtime(&mut self, runtime: Arc<dyn crate::sandbox::SandboxRuntime>) {
        self.sandbox_runtime = Some(runtime);
    }

    pub(crate) fn sandbox_runtime(&self) -> Option<&Arc<dyn crate::sandbox::SandboxRuntime>> {
        self.sandbox_runtime.as_ref()
    }

    /// The options the environment was created with.
    pub fn options(&self) -> &EnvironmentOptions {
        &self.options
    }

    /// Sets the charset codec used for template decoding, byte rendering, and charset-aware escaping.
    pub fn set_charset_codec(&mut self, codec: Arc<dyn crate::charset::CharsetCodec>) {
        self.charset_codec = Some(codec);
    }

    /// Returns the charset codec configured for this environment, if any.
    pub fn charset_codec(&self) -> Option<&dyn crate::charset::CharsetCodec> {
        self.charset_codec.as_deref()
    }

    fn invalidate(&mut self) {
        self.lexer = OnceLock::new();
        self.reset_globals();
    }

    /// Replaces the lexer options (delimiters, whitespace control).
    pub fn set_lexer_options(&mut self, options: LexerOptions) {
        self.lexer_options = options;
        self.invalidate();
    }

    /// Registers an extension. Fails when an extension with the same name exists.
    pub fn add_extension(&mut self, extension: impl Extension + 'static) -> Result<(), String> {
        self.invalidate();
        if self.set.has_extension(extension.name()) {
            return self.set.add_extension(Arc::new(extension));
        }
        extension.register_natives(&mut self.natives);
        if let Some(config) = extension.sandbox_config() {
            self.sandbox = Some(config);
        }
        if let Some(codec) = extension.charset_codec() {
            self.charset_codec = Some(codec);
        }
        self.set.add_extension(Arc::new(extension))
    }

    /// Whether a template was already compiled by this environment.
    pub(crate) fn has_loaded_templates(&self) -> bool {
        self.cache.has_loaded()
    }

    /// Whether an extension named `name` is registered (`hasExtension()`).
    pub fn has_extension(&self, name: &str) -> bool {
        self.set.has_extension(name)
    }

    /// Registers a filter (`addFilter()`).
    pub fn add_filter(&mut self, filter: Filter) {
        self.invalidate();
        self.set.add_filter(filter);
    }

    /// Registers a function (`addFunction()`).
    pub fn add_function(&mut self, function: Function) {
        self.invalidate();
        self.set.add_function(function);
    }

    /// Registers a test (`addTest()`).
    pub fn add_test(&mut self, test: Test) {
        self.invalidate();
        self.set.add_test(test);
    }

    /// Registers a tag (`addTokenParser()`).
    pub fn add_token_parser(&mut self, parser: impl TokenParser + 'static) {
        self.invalidate();
        self.set.add_token_parser(Arc::new(parser));
    }

    /// Registers a node visitor that runs over every compiled template (`addNodeVisitor()`).
    pub fn add_node_visitor(
        &mut self,
        factory: impl Fn() -> Box<dyn NodeVisitor> + Send + Sync + 'static,
    ) {
        self.set.add_node_visitor(Arc::new(factory));
    }

    /// Sets the fallback that resolves unknown filters (`registerUndefinedFilterCallback()`).
    pub fn register_undefined_filter_callback(
        &mut self,
        callback: impl Fn(&str) -> Option<Filter> + Send + Sync + 'static,
    ) {
        self.set
            .filter_callbacks
            .push(Arc::new(callback) as UndefinedFilter);
    }

    /// Sets the fallback that resolves unknown functions (`registerUndefinedFunctionCallback()`).
    pub fn register_undefined_function_callback(
        &mut self,
        callback: impl Fn(&str) -> Option<Function> + Send + Sync + 'static,
    ) {
        self.set
            .function_callbacks
            .push(Arc::new(callback) as UndefinedFunction);
    }

    /// Sets the fallback that resolves unknown tests (`registerUndefinedTestCallback()`).
    pub fn register_undefined_test_callback(
        &mut self,
        callback: impl Fn(&str) -> Option<Test> + Send + Sync + 'static,
    ) {
        self.set
            .test_callbacks
            .push(Arc::new(callback) as UndefinedTest);
    }

    /// Sets the fallback that resolves unknown tags (`registerUndefinedTokenParserCallback()`).
    pub fn register_undefined_token_parser_callback(
        &mut self,
        callback: impl Fn(&str) -> Option<Arc<dyn TokenParser>> + Send + Sync + 'static,
    ) {
        self.set
            .tag_callbacks
            .push(Arc::new(callback) as UndefinedTag);
    }

    /// `getFilter()`: exact name, then wildcard patterns, then the undefined callbacks.
    pub fn filter(&self, name: &str) -> Option<Arc<Filter>> {
        let r = self.set.resolved();
        if let Some(f) = r.filters.get(name) {
            return Some(f.clone());
        }
        for (pattern, filter) in &r.dynamic_filters {
            if let Some(args) = match_wildcard(pattern, name) {
                return Some(Arc::new(filter.with_dynamic_arguments(name, args)));
            }
        }
        self.set
            .filter_callbacks
            .iter()
            .find_map(|cb| cb(name))
            .map(Arc::new)
    }

    /// Looks up a function, including wildcard names and the undefined-function callback (`getFunction()`).
    pub fn function(&self, name: &str) -> Option<Arc<Function>> {
        let r = self.set.resolved();
        if let Some(f) = r.functions.get(name) {
            return Some(f.clone());
        }
        for (pattern, function) in &r.dynamic_functions {
            if let Some(args) = match_wildcard(pattern, name) {
                return Some(Arc::new(function.with_dynamic_arguments(name, args)));
            }
        }
        self.set
            .function_callbacks
            .iter()
            .find_map(|cb| cb(name))
            .map(Arc::new)
    }

    /// Looks up a test, including wildcard names and the undefined-test callback (`getTest()`).
    pub fn test(&self, name: &str) -> Option<Arc<Test>> {
        let r = self.set.resolved();
        if let Some(t) = r.tests.get(name) {
            return Some(t.clone());
        }
        for (pattern, test) in &r.dynamic_tests {
            if let Some(args) = match_wildcard(pattern, name) {
                return Some(Arc::new(test.with_dynamic_arguments(name, args)));
            }
        }
        self.set
            .test_callbacks
            .iter()
            .find_map(|cb| cb(name))
            .map(Arc::new)
    }

    /// Looks up the parser of tag `tag` (`getTokenParser()`).
    pub fn token_parser(&self, tag: &str) -> Option<Arc<dyn TokenParser>> {
        let r = self.set.resolved();
        if let Some(p) = r.parsers.get(tag) {
            return Some(p.clone());
        }
        self.set.tag_callbacks.iter().find_map(|cb| cb(tag))
    }

    /// The names of all registered filters.
    pub fn filter_names(&self) -> Vec<String> {
        self.set
            .resolved()
            .filters
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The names of all registered functions.
    pub fn function_names(&self) -> Vec<String> {
        self.set
            .resolved()
            .functions
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The names of all registered tests.
    pub fn test_names(&self) -> Vec<String> {
        self.set
            .resolved()
            .tests
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The names of all registered tags.
    pub fn token_parser_names(&self) -> Vec<String> {
        self.set
            .resolved()
            .parsers
            .names()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The operator and expression parsers contributed by the extensions.
    pub fn expression_parsers(&self) -> &ExpressionParsers {
        &self.set.resolved().expression_parsers
    }

    /// Fresh node visitors for one parse, in registration order.
    pub fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        self.set.node_visitors()
    }

    /// The registered extensions.
    pub fn extension_set(&self) -> &ExtensionSet {
        &self.set
    }

    /// The lexer, configured with the operators of the registered extensions.
    pub fn lexer(&self) -> &Lexer {
        self.lexer.get_or_init(|| {
            let operators = OperatorSet::new(self.expression_parsers().operator_tokens());
            Lexer::with_operators(self.lexer_options.clone(), operators)
        })
    }

    /// `Environment::tokenize()`.
    pub fn tokenize(&self, source: &Source) -> Result<TokenStream, Error> {
        self.lexer().tokenize(source)
    }

    /// `Environment::parse()` on an existing token stream.
    pub fn parse_stream(&self, stream: TokenStream) -> Result<Module, Error> {
        let source = stream.source().clone();
        let mut parser = Parser::new(self, stream);
        let node = parser.parse_module()?;
        Ok(Module::new(node, source, parser.take_deprecations()))
    }

    /// Tokenizes and parses a template.
    pub fn parse(&self, source: &Source) -> Result<Module, Error> {
        self.parse_stream(self.tokenize(source)?)
    }
}
