//! The state of one template execution: context variables, locals and blocks.

use super::template::Template;
use crate::value::{Array, Value};
use std::collections::HashMap;
use std::sync::Arc;

/// The implementation of a block: the template defining it and the block's name there
/// (differs from the key when a `use` tag aliases the block).
#[derive(Clone, Debug)]
pub struct BlockOwner {
    /// The template of the running code.
    pub tpl: Arc<Template>,
    /// The block name inside that template.
    pub block: String,
}

/// Block name to the implementation that wins (`$blocks` in PHP).
pub type BlockTable = HashMap<String, BlockOwner>;

/// A shared empty block table (cloning an `Arc` is cheaper than allocating one per scope).
pub(crate) fn empty_blocks() -> Arc<BlockTable> {
    thread_local! {
        static EMPTY: Arc<BlockTable> = Arc::new(HashMap::new());
    }
    EMPTY.with(Arc::clone)
}

pub(crate) fn empty_array() -> Arc<Array> {
    thread_local! {
        static EMPTY: Arc<Array> = Arc::new(Array::new());
    }
    EMPTY.with(Arc::clone)
}

/// The imported macro namespaces of a scope (`$macros`): variable name to template. Shared
/// copy-on-write; a scope without imports holds no allocation.
#[derive(Clone, Debug, Default)]
pub struct Macros(Option<Arc<HashMap<String, Arc<Template>>>>);

impl Macros {
    /// The template whose macros `name` exposes.
    pub fn get(&self, name: &str) -> Option<&Arc<Template>> {
        self.0.as_ref()?.get(name)
    }

    /// Binds `name` to the macros of `template`.
    pub fn insert(&mut self, name: String, template: Arc<Template>) {
        Arc::make_mut(self.0.get_or_insert_default()).insert(name, template);
    }
}

/// `$context` plus the temporary variables (`LocalVariable`) of the running template.
#[derive(Clone, Debug)]
pub struct Scope {
    /// The context variables (`$context`), shared copy-on-write.
    pub ctx: Arc<Array>,
    /// Temporary variables of the running template.
    pub locals: HashMap<String, Value>,
    /// The template of the running code.
    pub tpl: Arc<Template>,
    /// The winning block implementations (`$blocks`).
    pub blocks: Arc<BlockTable>,
    /// The imported macro namespaces (`$macros`).
    pub macros: Macros,
    /// Running a macro body: errors without a source belong to the calling template.
    pub in_macro: bool,
}

impl Scope {
    /// `$context[$name] = $value` (copy-on-write when the context is shared).
    pub fn set(&mut self, name: &str, value: Value) {
        Arc::make_mut(&mut self.ctx).insert_str(name, value);
    }

    /// A scope with `ctx` as the variables.
    pub fn new(ctx: impl Into<Arc<Array>>, tpl: Arc<Template>) -> Self {
        Scope {
            ctx: ctx.into(),
            locals: HashMap::new(),
            tpl,
            blocks: empty_blocks(),
            macros: Macros::default(),
            in_macro: false,
        }
    }
}
