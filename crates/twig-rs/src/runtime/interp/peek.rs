//! Borrowing evaluation of variable and attribute chains: `name`, `name.a.b`, `name['k']`
//! over arrays resolve to a reference into the context, so printing or testing the value
//! costs no clone (and no atomic reference-count traffic).

use super::Interp;
use super::lower::{self, Lowered, NameKind};
use crate::ast::Node;
use crate::runtime::scope::Scope;
use crate::value::Value;

impl Interp<'_> {
    /// The value of a plain variable or constant-key attribute chain resolving through arrays;
    /// `None` means "take the generic path".
    pub(crate) fn peek<'s>(&self, node: &Node, scope: &'s Scope) -> Option<&'s Value> {
        let meta = lower::meta(node, self.env);
        if meta.defined_test {
            return None;
        }
        match &meta.op {
            Lowered::Name {
                key,
                kind: NameKind::Plain,
                ..
            } => scope.ctx.get(key),
            Lowered::Attr(info) => {
                if info.has_args || info.call == "method" {
                    return None;
                }
                let key = info.item.as_ref()?.1.as_ref()?;
                match self.peek(node.node("node")?, scope)? {
                    Value::Array(a) => a.get(key),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
