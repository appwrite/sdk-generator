//! Heap size estimate of a node tree (used by the bounded template cache).

use super::{Attr, Node};
use std::mem::size_of;

/// Estimated heap bytes owned by `node`, excluding the `Node` value itself.
/// Shared resolved callables (`Arc<Filter>` ...) cost 0.
pub(crate) fn heap_bytes(node: &Node) -> usize {
    let mut total = opt_string(node.tag()) + opt_string(node.documentation());
    for (key, child) in node.children() {
        total += size_of::<(String, Node)>() + key.capacity() + heap_bytes(child);
    }
    for (key, attr) in node.attributes() {
        total += size_of::<(String, Attr)>() + key.capacity() + attr_heap(attr);
    }
    total
}

// `str::len` stands in for the capacity: the accessors hand out `&str`.
fn opt_string(s: Option<&str>) -> usize {
    s.map_or(0, str::len)
}

fn attr_heap(attr: &Attr) -> usize {
    match attr {
        Attr::Str(s) => s.capacity(),
        Attr::Node(n) => size_of::<Node>() + heap_bytes(n),
        Attr::List(items) => items.iter().map(|a| size_of::<Attr>() + attr_heap(a)).sum(),
        Attr::Map(items) => items
            .iter()
            .map(|(k, a)| size_of::<(String, Attr)>() + k.capacity() + attr_heap(a))
            .sum(),
        _ => 0,
    }
}
