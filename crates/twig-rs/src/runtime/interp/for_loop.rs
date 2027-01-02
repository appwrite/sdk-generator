//! The `for` tag (`ForNode`).

use super::Interp;
use super::lower::{self, ForInfo, Lowered};
use crate::ast::Node;
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::runtime::scope::empty_array;
use crate::value::{Array, Key, Value};
use std::sync::Arc;

/// The keys of the `loop` variable, interned once.
fn loop_keys() -> &'static [Key; 8] {
    thread_local! {
        static KEYS: &'static [Key; 8] = Box::leak(Box::new(
        [
            "parent",
            "index0",
            "index",
            "first",
            "revindex0",
            "revindex",
            "length",
            "last",
        ]
        .map(|k| Key::Str(Arc::from(k)))));
    }
    KEYS.with(|k| *k)
}

/// The sequence of a `for` tag: arrays are walked in place, other iterables are collected.
enum Items {
    Arr(Arc<Array>, usize),
    Vec(std::vec::IntoIter<(Value, Value)>),
}

impl Items {
    fn len(&self) -> usize {
        match self {
            Items::Arr(a, _) => a.len(),
            Items::Vec(v) => v.len(),
        }
    }

    fn next_pair(&mut self) -> Option<(Value, Value)> {
        match self {
            Items::Arr(a, i) => {
                let (k, v) = a.get_index(*i)?;
                *i += 1;
                Some((k.to_value(), v.clone()))
            }
            Items::Vec(v) => v.next(),
        }
    }
}

impl Interp<'_> {
    /// `for` without observable context bookkeeping (see `loop_scan`): runs in place, then drops
    /// body-created variables and restores shadowed ones, matching PHP's snapshot-and-merge.
    fn exec_for_simple(
        &mut self,
        node: &Node,
        scope: &mut Scope,
        info: &ForInfo,
        seq_n: &Node,
        body: &Node,
    ) -> Result<(), Error> {
        let seq = self.eval(seq_n, scope)?;
        let mut items = match &seq {
            Value::Array(a) => Items::Arr(a.clone(), 0),
            other => Items::Vec(self.iterable_pairs(other).into_iter()),
        };
        let length = items.len();
        // Only `loop` needs to know whether the sequence is countable.
        let countable = info.loop_fields != 0
            && (matches!(seq, Value::Array(_))
                || matches!(&seq, Value::Object(o) if self.access().count(&**o).is_some()));
        let (loop_key, key_key, val_key) = (&info.loop_key, &info.key_key, &info.val_key);
        let n0 = scope.ctx.len();
        let mut key_slot = None;
        let mut val_slot = None;
        // The names the loop shadows, in context order: PHP unsets the loop variables afterwards
        // and merges the snapshot back, so these come back at the end in their old order.
        let mut saved: Vec<(usize, &Key, Value)> = Vec::new();
        for k in [loop_key, key_key, val_key] {
            if let (Some(i), Some(v)) = (scope.ctx.index_of(k), scope.ctx.get(k))
                && !saved.iter().any(|(_, s, _)| *s == k)
            {
                saved.push((i, k, v.clone()));
            }
        }
        saved.sort_by_key(|(i, _, _)| *i);
        let lk = loop_keys();
        let len = length as i64;
        // A missing-property error lists the keys `loop` has, so only a countable sequence with
        // known property names gets the sparse array.
        let loop_fields = if countable {
            info.loop_fields & 0x7f
        } else {
            0x7f
        };
        let loop_used = info.loop_fields != 0;
        let mut loop_positions = [None; 7];
        let mut loop_len = 0;
        for (index, position) in loop_positions.iter_mut().enumerate() {
            if loop_fields & (1 << index) != 0 {
                *position = Some(loop_len);
                loop_len += 1;
            }
        }
        let mut lp: Arc<Array> = empty_array();
        let mut result = Ok(());
        let mut index0 = 0_i64;
        let mut iterated = false;
        while let Some((k, v)) = items.next_pair() {
            iterated = true;
            if let Err(e) = self.tick() {
                result = Err(e);
                break;
            }
            let ctx = Arc::make_mut(&mut scope.ctx);
            if index0 == 0 {
                key_slot = ctx.index_of(key_key);
                val_slot = ctx.index_of(val_key);
            }
            if loop_used {
                if let Some(slot) = ctx.get_mut(loop_key) {
                    *slot = Value::Null;
                }
                match Arc::get_mut(&mut lp) {
                    Some(a) if index0 > 0 => {
                        if let Some(position) = loop_positions[0] {
                            a.set_at(position, Value::Int(index0));
                        }
                        if let Some(position) = loop_positions[1] {
                            a.set_at(position, Value::Int(index0 + 1));
                        }
                        if let Some(position) = loop_positions[2] {
                            a.set_at(position, Value::Bool(false));
                        }
                        if countable {
                            if let Some(position) = loop_positions[3] {
                                a.set_at(position, Value::Int(len - 1 - index0));
                            }
                            if let Some(position) = loop_positions[4] {
                                a.set_at(position, Value::Int(len - index0));
                            }
                            if let Some(position) = loop_positions[6] {
                                a.set_at(position, Value::Bool(index0 == len - 1));
                            }
                        }
                    }
                    _ => {
                        // The `parent` entry is left out: nothing in the loop can read it.
                        let mut a = Array::with_capacity(loop_len);
                        if loop_positions[0].is_some() {
                            a.insert(lk[1].clone(), Value::Int(index0));
                        }
                        if loop_positions[1].is_some() {
                            a.insert(lk[2].clone(), Value::Int(index0 + 1));
                        }
                        if loop_positions[2].is_some() {
                            a.insert(lk[3].clone(), Value::Bool(index0 == 0));
                        }
                        if countable {
                            if loop_positions[3].is_some() {
                                a.insert(lk[4].clone(), Value::Int(len - 1 - index0));
                            }
                            if loop_positions[4].is_some() {
                                a.insert(lk[5].clone(), Value::Int(len - index0));
                            }
                            if loop_positions[5].is_some() {
                                a.insert(lk[6].clone(), Value::Int(len));
                            }
                            if loop_positions[6].is_some() {
                                a.insert(lk[7].clone(), Value::Bool(index0 == len - 1));
                            }
                        }
                        lp = Arc::new(a);
                    }
                }
                ctx.set(loop_key, Value::Array(lp.clone()));
            }
            key_slot = ctx.set_at_or_insert(key_slot, key_key, k);
            val_slot = ctx.set_at_or_insert(val_slot, val_key, v);
            index0 += 1;
            if let Err(e) = self.exec(body, scope) {
                result = Err(e);
                break;
            }
        }
        if result.is_ok()
            && !iterated
            && let Some(e) = node.node("else")
        {
            result = self.exec(e, scope);
        }
        let ctx = Arc::make_mut(&mut scope.ctx);
        for k in [loop_key, key_key, val_key] {
            ctx.remove(k);
        }
        ctx.truncate(n0 - saved.len());
        for (_, k, v) in saved {
            ctx.set(k, v);
        }
        result
    }

    /// `CoreExtension::ensureTraversable()` as key/value pairs.
    pub(crate) fn iterable_pairs(&self, v: &Value) -> Vec<(Value, Value)> {
        match v {
            Value::Array(a) => a.iter().map(|(k, v)| (k.to_value(), v.clone())).collect(),
            Value::Object(o) => self.access().iterate(&**o).unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn exec_for(&mut self, node: &Node, scope: &mut Scope) -> Result<(), Error> {
        self.line = node.line();
        let (Some(key_t), Some(val_t), Some(seq_n), Some(body)) = (
            node.node("key_target"),
            node.node("value_target"),
            node.node("seq"),
            node.node("body"),
        ) else {
            return Ok(());
        };
        let Lowered::For(info) = &lower::meta(node, self.env).op else {
            return Ok(());
        };
        let _ = (key_t, val_t);
        if info.simple {
            return self.exec_for_simple(node, scope, info, seq_n, body);
        }
        // `$context['_parent'] = $context;` comes first: the sequence expression sees it.
        let parent = scope.ctx.clone();
        scope.set("_parent", Value::Array(parent.clone()));
        let seq = self.eval(seq_n, scope)?;
        let mut items = match &seq {
            Value::Array(a) => Items::Arr(a.clone(), 0),
            other => Items::Vec(self.iterable_pairs(other).into_iter()),
        };
        scope.set("_seq", seq.clone());
        let has_else = node.has_node("else");
        if has_else {
            scope.set("_iterated", Value::Bool(false));
        }
        let length = items.len();
        let countable = matches!(seq, Value::Array(_))
            || matches!(&seq, Value::Object(o) if self.access().count(&**o).is_some());
        let (loop_key, key_key, val_key) = (&info.loop_key, &info.key_key, &info.val_key);
        let lk = loop_keys();
        let len = length as i64;
        // The `loop` array is updated in place while nothing else holds it.
        let mut lp: Arc<Array> = empty_array();
        let mut result = Ok(());
        let mut index0 = 0_i64;
        while let Some((k, v)) = items.next_pair() {
            let ctx = Arc::make_mut(&mut scope.ctx);
            if let Some(slot) = ctx.get_mut(loop_key) {
                *slot = Value::Null;
            }
            if let Err(e) = self.tick() {
                result = Err(e);
                break;
            }
            match Arc::get_mut(&mut lp) {
                Some(a) if index0 > 0 => {
                    a.set_at(1, Value::Int(index0));
                    a.set_at(2, Value::Int(index0 + 1));
                    a.set_at(3, Value::Bool(false));
                    if countable {
                        a.set_at(4, Value::Int(len - 1 - index0));
                        a.set_at(5, Value::Int(len - index0));
                        a.set_at(7, Value::Bool(index0 == len - 1));
                    }
                }
                _ => {
                    let mut a = Array::with_capacity(8);
                    a.insert(lk[0].clone(), Value::Array(parent.clone()));
                    a.insert(lk[1].clone(), Value::Int(index0));
                    a.insert(lk[2].clone(), Value::Int(index0 + 1));
                    a.insert(lk[3].clone(), Value::Bool(index0 == 0));
                    if countable {
                        a.insert(lk[4].clone(), Value::Int(len - 1 - index0));
                        a.insert(lk[5].clone(), Value::Int(len - index0));
                        a.insert(lk[6].clone(), Value::Int(len));
                        a.insert(lk[7].clone(), Value::Bool(index0 == len - 1));
                    }
                    lp = Arc::new(a);
                }
            }
            ctx.set(loop_key, Value::Array(lp.clone()));
            ctx.set(key_key, k);
            ctx.set(val_key, v);
            if has_else {
                ctx.insert_str("_iterated", Value::Bool(true));
            }
            index0 += 1;
            if let Err(e) = self.exec(body, scope) {
                result = Err(e);
                break;
            }
        }
        let iterated = scope
            .ctx
            .get_str("_iterated")
            .is_some_and(|v| matches!(v, Value::Bool(true)));
        if result.is_ok()
            && has_else
            && !iterated
            && let Some(e) = node.node("else")
        {
            result = self.exec(e, scope);
        }
        // Restore the outer context: keep inner changes to outer variables.
        let ctx = Arc::make_mut(&mut scope.ctx);
        for name in ["_seq", "_parent", "_iterated", "loop"] {
            ctx.remove_str(name);
        }
        ctx.remove_str(&info.key_name);
        ctx.remove_str(&info.val_name);
        ctx.retain_keys(|k| parent.contains_key(k));
        for (k, v) in parent.iter() {
            if !ctx.contains_key(k) {
                ctx.insert(k.clone(), v.clone());
            }
        }
        result
    }
}
