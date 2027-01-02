//! A stable, normalised text dump of an AST, used to compare against PHP.
//!
//! `tools/php-oracle/parse.php` emits the same format; tests compare byte for byte.
//!
//! ```text
//! <Class> line=<n>[ tag=<tag>][ doc=<json string>]
//!   attr <name> = <value>            attributes sorted by name, `_*` hidden
//!   attr <name> =                    node-valued attribute: the node follows,
//!     <Class> line=...               indented by two more spaces
//!   node <key> =                     children in insertion order, same layout
//!     <Class> line=...
//! ```
//!
//! Values: `null`, `true`, `false`, integers, `float(0x<16 hex digits of the
//! IEEE-754 bits>)`, JSON strings (no escaped `/` or non-ASCII; ` ` and
//! ` ` escaped), lists `[v, v]`, maps `{"k": v}`, and callables
//! `filter("name")`, `function("name")`, `test("name")`.

use super::node::{Attr, Node};
use std::fmt::Write;

/// Dumps `node` (and its subtree) in the normalised format.
pub fn dump(node: &Node) -> String {
    let mut out = String::new();
    dump_node(node, 0, &mut out);
    out
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn dump_node(node: &Node, level: usize, out: &mut String) {
    indent(level, out);
    let line = if node.line() == super::LINE_UNKNOWN {
        "-1".to_owned()
    } else {
        node.line().to_string()
    };
    let _ = write!(out, "{} line={line}", node.kind().php_name());
    if let Some(tag) = node.tag().filter(|t| !t.is_empty()) {
        let _ = write!(out, " tag={tag}");
    }
    if let Some(doc) = node.documentation() {
        out.push_str(" doc=");
        json_string(doc, out);
    }
    out.push('\n');
    let mut attrs: Vec<&(String, Attr)> = node
        .attributes()
        .iter()
        .filter(|(k, _)| !Node::is_internal_attr(k))
        .collect();
    attrs.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    for (name, value) in attrs {
        indent(level + 1, out);
        match value {
            Attr::Node(inner) => {
                let _ = writeln!(out, "attr {name} =");
                dump_node(inner, level + 2, out);
            }
            other => {
                let _ = write!(out, "attr {name} = ");
                scalar(other, out);
                out.push('\n');
            }
        }
    }
    for (key, child) in node.children() {
        indent(level + 1, out);
        let _ = writeln!(out, "node {key} =");
        dump_node(child, level + 2, out);
    }
}

fn scalar(value: &Attr, out: &mut String) {
    match value {
        Attr::Null => out.push_str("null"),
        Attr::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Attr::Int(i) => {
            let _ = write!(out, "{i}");
        }
        Attr::Float(f) => {
            let _ = write!(out, "float(0x{:016x})", f.to_bits());
        }
        Attr::Str(s) => json_string(s, out),
        Attr::List(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                scalar(item, out);
            }
            out.push(']');
        }
        // PHP cannot tell an empty map from an empty list: it is always `[]`.
        Attr::Map(items) if items.is_empty() => out.push_str("[]"),
        Attr::Map(items) => {
            out.push('{');
            for (i, (k, v)) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                json_string(k, out);
                out.push_str(": ");
                scalar(v, out);
            }
            out.push('}');
        }
        Attr::Filter(f) => {
            out.push_str("filter(");
            json_string(f.name(), out);
            out.push(')');
        }
        Attr::Function(f) => {
            out.push_str("function(");
            json_string(f.name(), out);
            out.push(')');
        }
        Attr::Test(t) => {
            out.push_str("test(");
            json_string(t.name(), out);
            out.push(')');
        }
        Attr::Node(_) => out.push_str("<node>"),
    }
}

/// Encodes like PHP `json_encode` with `JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE`.
fn json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
