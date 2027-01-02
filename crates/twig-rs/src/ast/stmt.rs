//! Constructors of the statement nodes (`Twig\Node\*`).

use super::expr::{RESERVED_NAME_PREFIX, array_pairs, constant, empty_node, nodes};
use super::kind::NodeKind as K;
use super::node::{Attr, Node};
use crate::error::Error;

fn named(kind: K, nodes: Vec<(&str, Node)>, attrs: Vec<(&str, Attr)>, line: usize) -> Node {
    Node::new(
        kind,
        nodes.into_iter().map(|(k, n)| (k.to_owned(), n)).collect(),
        attrs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        line,
    )
}

/// `new TextNode($data, $line)`.
pub fn text(data: &str, line: usize) -> Node {
    named(K::TextNode, vec![], vec![("data", data.into())], line)
}

/// `TextNode::isBlank()`.
pub fn is_blank_text(node: &Node) -> bool {
    let data = match node.attr("data") {
        Some(Attr::Str(s)) => s.as_str(),
        _ => return false,
    };
    let space = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
    };
    if space(data) {
        return true;
    }
    if data.contains('\u{feff}') {
        let rest = data.as_bytes().get(3..).unwrap_or(&[]);
        return rest.is_empty() || space(&String::from_utf8_lossy(rest));
    }
    false
}

/// `new PrintNode($expr, $line)`.
pub fn print(expr: Node, line: usize) -> Node {
    named(K::PrintNode, vec![("expr", expr)], vec![], line)
}

/// `new BodyNode($nodes, [], $line)` with numbered children.
pub fn body(children: Vec<Node>, line: usize) -> Node {
    Node::with_list(K::BodyNode, children, line)
}

/// `new ConfigNode($line)`.
pub fn config(line: usize) -> Node {
    named(K::ConfigNode, vec![], vec![], line)
}

/// `new MacroDeclarationNode($name, $line)`.
pub fn macro_declaration(name: &str, line: usize) -> Node {
    named(
        K::MacroDeclarationNode,
        vec![],
        vec![("name", name.into())],
        line,
    )
}

/// `new FlushNode($line)`.
pub fn flush(line: usize) -> Node {
    named(K::FlushNode, vec![], vec![], line)
}

/// `new DoNode($expr, $line)`.
pub fn do_node(expr: Node, line: usize) -> Node {
    named(K::DoNode, vec![("expr", expr)], vec![], line)
}

/// `new DeprecatedNode($expr, $line)`.
pub fn deprecated(expr: Node, line: usize) -> Node {
    named(K::DeprecatedNode, vec![("expr", expr)], vec![], line)
}

/// `new BlockNode($name, $body, $line)`.
pub fn block(name: &str, body: Node, line: usize) -> Node {
    named(
        K::BlockNode,
        vec![("body", body)],
        vec![("name", name.into())],
        line,
    )
}

/// `new BlockReferenceNode($name, $line)`.
pub fn block_reference(name: &str, line: usize) -> Node {
    named(
        K::BlockReferenceNode,
        vec![],
        vec![("name", name.into())],
        line,
    )
}

/// `new AutoEscapeNode($value, $body, $line)`.
pub fn auto_escape(value: Attr, body: Node, line: usize) -> Node {
    named(
        K::AutoEscapeNode,
        vec![("body", body)],
        vec![("value", value)],
        line,
    )
}

/// `new SandboxNode($body, $line)`.
pub fn sandbox(body: Node, line: usize) -> Node {
    named(K::SandboxNode, vec![("body", body)], vec![], line)
}

/// `new WithNode($body, $variables, $only, $line)`.
pub fn with(body: Node, variables: Option<Node>, only: bool, line: usize) -> Node {
    let mut nodes = vec![("body", body)];
    if let Some(v) = variables {
        nodes.push(("variables", v));
    }
    named(K::WithNode, nodes, vec![("only", only.into())], line)
}

/// `new IfNode($tests, $else, $line)`; every test is wrapped in a `true` test.
pub fn if_node(mut tests: Node, otherwise: Option<Node>, line: usize) -> Node {
    let count = tests.len();
    let mut i = 0;
    while i < count {
        if let Some(slot) = tests.node_mut(&i.to_string()) {
            let test = std::mem::take(slot);
            *slot = super::expr::true_test_wrap(test);
        }
        i += 2;
    }
    let mut nodes = vec![("tests", tests)];
    if let Some(e) = otherwise {
        nodes.push(("else", e));
    }
    named(K::IfNode, nodes, vec![], line)
}

/// `new ForElseNode($body, $line)`.
pub fn for_else(body: Node, line: usize) -> Node {
    named(K::ForElseNode, vec![("body", body)], vec![], line)
}

/// `new ForNode(...)` (the `ifexpr` argument is always null in Twig 3.31 parsing).
pub fn for_node(
    key_target: Node,
    value_target: Node,
    seq: Node,
    body: Node,
    otherwise: Option<Node>,
    line: usize,
) -> Node {
    let loop_node = named(
        K::ForLoopNode,
        vec![],
        vec![
            ("with_loop", false.into()),
            ("ifexpr", false.into()),
            ("else", false.into()),
        ],
        line,
    );
    let body = nodes(vec![body, loop_node], 0);
    let mut children = vec![
        ("key_target", key_target),
        ("value_target", value_target),
        ("seq", seq),
        ("body", body),
    ];
    if let Some(e) = otherwise {
        children.push(("else", e));
    }
    named(K::ForNode, children, vec![("with_loop", true.into())], line)
}

/// `new SetNode($capture, $names, $values, $line)`.
pub fn set(capture: bool, names: Node, values: Node, line: usize) -> Node {
    let mut capture = capture;
    let mut safe = false;
    let mut values = values;
    if capture {
        safe = true;
        let vline = values.line();
        if values.kind() == K::Nodes && values.is_empty() {
            values = constant(Attr::Str(String::new()), vline);
            capture = false;
        } else if values.kind() == K::TextNode {
            let data = values.attr("data").cloned().unwrap_or(Attr::Null);
            values = constant(data, vline);
            capture = false;
        } else if values.kind() == K::PrintNode
            && values
                .node("expr")
                .is_some_and(|e| e.kind() == K::ConstantExpression)
        {
            values = values.remove_node("expr").unwrap_or_default();
            capture = false;
        } else {
            values = named(
                K::CaptureNode,
                vec![("body", values)],
                vec![("raw", false.into())],
                vline,
            );
        }
    }
    named(
        K::SetNode,
        vec![("names", names), ("values", values)],
        vec![("capture", capture.into()), ("safe", safe.into())],
        line,
    )
}

/// `new ImportNode($expr, $var, $line)`.
pub fn import(expr: Node, var: Node, line: usize) -> Node {
    named(
        K::ImportNode,
        vec![("expr", expr), ("var", var)],
        vec![],
        line,
    )
}

/// `new IncludeNode($expr, $variables, $only, $ignoreMissing, $line)`.
pub fn include(
    expr: Node,
    variables: Option<Node>,
    only: bool,
    ignore_missing: bool,
    line: usize,
) -> Node {
    let mut nodes = vec![("expr", expr)];
    if let Some(v) = variables {
        nodes.push(("variables", v));
    }
    named(
        K::IncludeNode,
        nodes,
        vec![
            ("only", only.into()),
            ("ignore_missing", ignore_missing.into()),
        ],
        line,
    )
}

/// `new EmbedNode($name, $index, $variables, $only, $ignoreMissing, $line)`.
pub fn embed(
    name: &str,
    index: i64,
    variables: Option<Node>,
    only: bool,
    ignore_missing: bool,
    line: usize,
) -> Node {
    let mut node = include(
        constant(Attr::Str("not_used".into()), line),
        variables,
        only,
        ignore_missing,
        line,
    );
    node = Node::new(
        K::EmbedNode,
        node.children().to_vec(),
        node.attributes().to_vec(),
        line,
    );
    node.set_attr("name", name);
    node.set_attr("index", Attr::Int(index));
    node
}

/// `new TypeNode($name, $type, $optional, $line)`.
pub fn type_node(name: &str, ty: &str, optional: bool, line: usize) -> Node {
    named(
        K::TypeNode,
        vec![],
        vec![
            ("name", name.into()),
            ("type", ty.into()),
            ("optional", optional.into()),
        ],
        line,
    )
}

/// `new TypesNode($types, $line)`; `types` is `(name, type, optional)` per entry.
pub fn types(entries: &[(String, String, bool)], line: usize) -> Node {
    let children = entries
        .iter()
        .map(|(n, t, o)| (n.clone(), type_node(n, t, *o, line)))
        .collect();
    let mapping = entries
        .iter()
        .map(|(n, t, o)| {
            (
                n.clone(),
                Attr::Map(vec![
                    ("type".to_owned(), Attr::Str(t.clone())),
                    ("optional".to_owned(), Attr::Bool(*o)),
                ]),
            )
        })
        .collect();
    Node::new(
        K::TypesNode,
        children,
        vec![("mapping".to_owned(), Attr::Map(mapping))],
        line,
    )
}

fn strip_reserved(name: &str) -> &str {
    name.strip_prefix(RESERVED_NAME_PREFIX).unwrap_or(name)
}

/// `new MacroNode(...)`, validating the argument list.
pub fn macro_node(
    name: &str,
    body: Node,
    arguments: Node,
    line: usize,
    variadic: Option<&str>,
) -> Result<Node, Error> {
    let mut seen: Vec<String> = Vec::new();
    for (key, value) in array_pairs(&arguments) {
        let arg = key.name_attr().unwrap_or_default().to_owned();
        let err = |m: String| Error::syntax(m).at_line(value.line());
        if arg == format!("{RESERVED_NAME_PREFIX}varargs") {
            return Err(err(format!(
                "The argument \"varargs\" in macro \"{name}\" cannot be defined because the variable \"varargs\" is reserved for arbitrary arguments."
            )));
        }
        if let Some(v) = variadic
            && v == strip_reserved(&arg)
        {
            return Err(err(format!(
                "The variadic argument \"{v}\" in macro \"{name}\" cannot have the same name as another argument."
            )));
        }
        if seen.contains(&arg) {
            return Err(err(format!(
                "Argument \"{}\" is defined twice for macro \"{name}\".",
                strip_reserved(&arg)
            )));
        }
        seen.push(arg);
    }
    Ok(named(
        K::MacroNode,
        vec![("body", body), ("arguments", arguments)],
        vec![
            ("name", name.into()),
            ("variadic_name", variadic.map_or(Attr::Null, Attr::from)),
        ],
        line,
    ))
}

/// `new MacrosNode($macros)`; the macros are keyed by name.
pub fn macros(items: Vec<(String, Node)>) -> Node {
    Node::new(K::MacrosNode, items, vec![], 0)
}

/// `new ModuleNode(...)`.
pub fn module(
    body: Node,
    parent: Option<Node>,
    blocks: Node,
    macros: Node,
    traits: Node,
    embedded_templates: Node,
) -> Node {
    let mut children = vec![
        ("body", body),
        ("blocks", blocks),
        ("macros", macros),
        ("traits", traits),
        ("display_start", nodes(vec![], 0)),
        ("display_end", nodes(vec![], 0)),
        ("constructor_start", nodes(vec![], 0)),
        ("constructor_end", nodes(vec![], 0)),
        ("class_end", nodes(vec![], 0)),
    ];
    if let Some(p) = parent {
        children.push(("parent", p));
    }
    named(
        K::ModuleNode,
        children,
        vec![
            ("index", Attr::Null),
            (
                "embedded_templates",
                Attr::Node(Box::new(embedded_templates)),
            ),
            ("strategy", false.into()),
            ("escaper", false.into()),
        ],
        1,
    )
}

/// An empty container: `new Nodes()` or `new EmptyNode()` depending on `empty`.
pub fn nodes_or_empty(children: Vec<Node>, line: usize) -> Node {
    if children.is_empty() {
        empty_node(line)
    } else {
        nodes(children, line)
    }
}
