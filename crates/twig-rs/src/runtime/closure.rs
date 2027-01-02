//! Arrow functions as values.

use super::scope::{BlockTable, Macros, Scope};
use super::template::Template;
use crate::ast::Node;
use crate::value::{Array, Key, Object};
use std::any::Any;
use std::sync::{Arc, Mutex, PoisonError};

/// The static part of `fn(x) => expr`, derived once per arrow-function node.
#[derive(Debug)]
pub(crate) struct ArrowDef {
    pub(crate) keys: Vec<Key>,
    pub(crate) expr: Node,
}

/// `fn(x) => expr` with the context captured at creation (`function ($__x__) use ($context)`).
#[derive(Debug)]
pub struct Closure {
    pub(crate) def: Arc<ArrowDef>,
    pub(crate) captured: Arc<Array>,
    pub(crate) tpl: Arc<Template>,
    pub(crate) blocks: Arc<BlockTable>,
    pub(crate) macros: Macros,
    /// The scope of the previous call, reused so repeated calls (`sort`, `map`) do not rebuild it.
    spare: Mutex<Option<Scope>>,
}

impl Closure {
    pub(crate) fn new(
        def: Arc<ArrowDef>,
        captured: Arc<Array>,
        tpl: Arc<Template>,
        blocks: Arc<BlockTable>,
        macros: Macros,
    ) -> Self {
        Closure {
            def,
            captured,
            tpl,
            blocks,
            macros,
            spare: Mutex::new(None),
        }
    }

    /// A scope over the captured context (the spare one of the last call when available).
    pub(crate) fn take_scope(&self) -> Scope {
        let spare = self
            .spare
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        spare.unwrap_or_else(|| {
            let mut s = Scope::new(self.captured.clone(), self.tpl.clone());
            s.blocks = self.blocks.clone();
            s.macros = self.macros.clone();
            s
        })
    }

    pub(crate) fn put_scope(&self, scope: Scope) {
        *self.spare.lock().unwrap_or_else(PoisonError::into_inner) = Some(scope);
    }
}

impl Object for Closure {
    fn type_name(&self) -> &str {
        "Closure"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
