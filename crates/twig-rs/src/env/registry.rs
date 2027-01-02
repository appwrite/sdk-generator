use super::callable::{Filter, Function, Test};
use super::extension::Extension;
use crate::ast::NodeVisitor;
use crate::parser::operators::ExpressionParsers;
use crate::parser::tags::TokenParser;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// Matches `name` against a wildcard pattern (each `*` a lazy `(.*?)` group), returning the captures.
pub fn match_wildcard(pattern: &str, name: &str) -> Option<Vec<String>> {
    if let Some((prefix, suffix)) = pattern.split_once('*')
        && !suffix.contains('*')
    {
        let capture = name.strip_prefix(prefix)?.strip_suffix(suffix)?;
        return Some(vec![capture.to_owned()]);
    }
    let parts: Vec<&str> = pattern.split('*').collect();
    let mut memo = HashMap::new();
    match_parts(&parts, name, 0, 0, &mut memo)?;

    let mut captures = Vec::new();
    let mut byte_pos = 0;
    for (part_idx, part) in parts.iter().enumerate().take(parts.len() - 1) {
        let capture_start = byte_pos + part.len();
        let capture_end = memo.get(&(part_idx, byte_pos)).copied().flatten()?;
        captures.push(name[capture_start..capture_end].to_owned());
        byte_pos = capture_end;
    }
    Some(captures)
}

/// Returns the selected wildcard end position for a successful state.
/// `None` means the state cannot match. State positions are always UTF-8 boundaries.
fn match_parts(
    parts: &[&str],
    text: &str,
    part_idx: usize,
    byte_pos: usize,
    memo: &mut HashMap<(usize, usize), Option<usize>>,
) -> Option<usize> {
    if let Some(result) = memo.get(&(part_idx, byte_pos)) {
        return *result;
    }

    let result = if let Some(&part) = parts.get(part_idx) {
        if let Some(after) = text[byte_pos..].strip_prefix(part) {
            let after_pos = byte_pos + part.len();
            if part_idx + 1 == parts.len() {
                after.is_empty().then_some(after_pos)
            } else {
                let mut end = after_pos;
                loop {
                    if match_parts(parts, text, part_idx + 1, end, memo).is_some() {
                        break Some(end);
                    }
                    if end == text.len() {
                        break None;
                    }
                    end += text[end..].chars().next()?.len_utf8();
                }
            }
        } else {
            None
        }
    } else {
        None
    };
    memo.insert((part_idx, byte_pos), result);
    result
}

/// An insertion-ordered map where overwriting a key keeps its position (PHP array semantics).
#[derive(Debug, Clone)]
pub struct OrderedMap<T: ?Sized> {
    items: Vec<(String, Arc<T>)>,
    index: HashMap<String, usize>,
}

impl<T: ?Sized> Default for OrderedMap<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            index: HashMap::new(),
        }
    }
}

impl<T: ?Sized> OrderedMap<T> {
    /// Adds or replaces `name`; replacing keeps the original position.
    pub fn insert(&mut self, name: &str, value: Arc<T>) {
        match self.index.get(name) {
            Some(&i) => self.items[i].1 = value,
            None => {
                self.index.insert(name.to_owned(), self.items.len());
                self.items.push((name.to_owned(), value));
            }
        }
    }

    /// The entry named `name`.
    pub fn get(&self, name: &str) -> Option<&Arc<T>> {
        self.index.get(name).map(|&i| &self.items[i].1)
    }

    /// The names in registration order.
    pub fn names(&self) -> Vec<&str> {
        self.items.iter().map(|(k, _)| k.as_str()).collect()
    }

    /// The entries in registration order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Arc<T>)> {
        self.items.iter().map(|(k, v)| (k.as_str(), v))
    }

    /// The number of entries.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether there are no entries.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Callbacks consulted when a name is unknown (`registerUndefined*Callback`).
pub type UndefinedFilter = Arc<dyn Fn(&str) -> Option<Filter> + Send + Sync>;
pub type UndefinedFunction = Arc<dyn Fn(&str) -> Option<Function> + Send + Sync>;
pub type UndefinedTest = Arc<dyn Fn(&str) -> Option<Test> + Send + Sync>;
pub type UndefinedTag = Arc<dyn Fn(&str) -> Option<Arc<dyn TokenParser>> + Send + Sync>;

/// `StagingExtension`: what was added directly on the environment.
#[derive(Default)]
struct Staging {
    filters: Vec<Filter>,
    functions: Vec<Function>,
    tests: Vec<Test>,
    token_parsers: Vec<Arc<dyn TokenParser>>,
    visitors: Vec<Arc<dyn Fn() -> Box<dyn NodeVisitor> + Send + Sync>>,
}

/// Everything resolved from the registered extensions.
pub(crate) struct Resolved {
    pub filters: OrderedMap<Filter>,
    pub dynamic_filters: Vec<(String, Arc<Filter>)>,
    pub functions: OrderedMap<Function>,
    pub dynamic_functions: Vec<(String, Arc<Function>)>,
    pub tests: OrderedMap<Test>,
    pub dynamic_tests: Vec<(String, Arc<Test>)>,
    pub parsers: OrderedMap<dyn TokenParser>,
    pub expression_parsers: ExpressionParsers,
}

/// Registered extensions plus the lazily resolved lookup tables.
#[derive(Default)]
pub struct ExtensionSet {
    extensions: Vec<Arc<dyn Extension>>,
    staging: Staging,
    pub(crate) filter_callbacks: Vec<UndefinedFilter>,
    pub(crate) function_callbacks: Vec<UndefinedFunction>,
    pub(crate) test_callbacks: Vec<UndefinedTest>,
    pub(crate) tag_callbacks: Vec<UndefinedTag>,
    resolved: OnceLock<Resolved>,
}

impl ExtensionSet {
    /// An empty extension set.
    pub fn new() -> Self {
        Self::default()
    }

    fn invalidate(&mut self) {
        self.resolved = OnceLock::new();
    }

    /// Registers an extension; fails if one with the same name exists.
    pub fn add_extension(&mut self, extension: Arc<dyn Extension>) -> Result<(), String> {
        if self.extensions.iter().any(|e| e.name() == extension.name()) {
            return Err(format!(
                "Unable to register extension \"{}\" as it is already registered.",
                extension.name()
            ));
        }
        self.extensions.push(extension);
        self.invalidate();
        Ok(())
    }

    /// The registered extensions in registration order.
    pub fn extensions(&self) -> &[Arc<dyn Extension>] {
        &self.extensions
    }

    /// Whether an extension named `name` is registered.
    pub fn has_extension(&self, name: &str) -> bool {
        self.extensions.iter().any(|e| e.name() == name)
    }

    /// Adds a filter directly, outside any extension.
    pub fn add_filter(&mut self, filter: Filter) {
        self.staging.filters.push(filter);
        self.invalidate();
    }

    /// Adds a function directly, outside any extension.
    pub fn add_function(&mut self, function: Function) {
        self.staging.functions.push(function);
        self.invalidate();
    }

    /// Adds a test directly, outside any extension.
    pub fn add_test(&mut self, test: Test) {
        self.staging.tests.push(test);
        self.invalidate();
    }

    /// Adds a tag directly, outside any extension.
    pub fn add_token_parser(&mut self, parser: Arc<dyn TokenParser>) {
        self.staging.token_parsers.push(parser);
        self.invalidate();
    }

    /// Adds a node visitor directly, outside any extension.
    pub fn add_node_visitor(
        &mut self,
        factory: Arc<dyn Fn() -> Box<dyn NodeVisitor> + Send + Sync>,
    ) {
        self.staging.visitors.push(factory);
        self.invalidate();
    }

    pub(crate) fn resolved(&self) -> &Resolved {
        self.resolved.get_or_init(|| self.resolve())
    }

    /// Node visitors of all extensions, in registration order.
    pub fn node_visitors(&self) -> Vec<Box<dyn NodeVisitor>> {
        let mut visitors: Vec<Box<dyn NodeVisitor>> = self
            .extensions
            .iter()
            .flat_map(|e| e.node_visitors())
            .collect();
        visitors.extend(self.staging.visitors.iter().map(|f| f()));
        visitors
    }

    fn resolve(&self) -> Resolved {
        let mut r = Resolved {
            filters: OrderedMap::default(),
            dynamic_filters: Vec::new(),
            functions: OrderedMap::default(),
            dynamic_functions: Vec::new(),
            tests: OrderedMap::default(),
            dynamic_tests: Vec::new(),
            parsers: OrderedMap::default(),
            expression_parsers: ExpressionParsers::default(),
        };
        for ext in &self.extensions {
            Self::init_extension(&mut r, ext.as_ref());
        }
        let s = &self.staging;
        for f in &s.filters {
            Self::add_named(
                &mut r.filters,
                &mut r.dynamic_filters,
                f.dynamic_name(),
                f.clone(),
            );
        }
        for f in &s.functions {
            Self::add_named(
                &mut r.functions,
                &mut r.dynamic_functions,
                f.dynamic_name(),
                f.clone(),
            );
        }
        for t in &s.tests {
            Self::add_named(
                &mut r.tests,
                &mut r.dynamic_tests,
                t.dynamic_name(),
                t.clone(),
            );
        }
        for p in &s.token_parsers {
            r.parsers.insert(p.tag(), p.clone());
        }
        r
    }

    fn add_named<T>(
        map: &mut OrderedMap<T>,
        dynamic: &mut Vec<(String, Arc<T>)>,
        name: &str,
        value: T,
    ) {
        let value = Arc::new(value);
        map.insert(name, value.clone());
        if name.contains('*') {
            match dynamic.iter_mut().find(|(p, _)| p == name) {
                Some(slot) => slot.1 = value,
                None => dynamic.push((name.to_owned(), value)),
            }
        }
    }

    fn init_extension(r: &mut Resolved, ext: &dyn Extension) {
        for f in ext.filters() {
            Self::add_named(
                &mut r.filters,
                &mut r.dynamic_filters,
                f.dynamic_name().to_owned().as_str(),
                f,
            );
        }
        for f in ext.functions() {
            Self::add_named(
                &mut r.functions,
                &mut r.dynamic_functions,
                f.dynamic_name().to_owned().as_str(),
                f,
            );
        }
        for t in ext.tests() {
            Self::add_named(
                &mut r.tests,
                &mut r.dynamic_tests,
                t.dynamic_name().to_owned().as_str(),
                t,
            );
        }
        for p in ext.token_parsers() {
            r.parsers.insert(p.tag(), p.clone());
        }
        r.expression_parsers.add(ext.expression_parsers());
    }
}

#[cfg(test)]
mod tests {
    use super::match_wildcard;

    #[test]
    fn wildcard_mismatch_with_many_lazy_groups_is_bounded() {
        assert_eq!(match_wildcard("*a*a*a*a*a*b", &"a".repeat(64)), None);
    }
}
