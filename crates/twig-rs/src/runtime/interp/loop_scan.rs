//! Static check for the `for` tag: can anything in the loop observe the bookkeeping PHP keeps
//! in the context (`_parent`, `_seq`, `_iterated`, the `parent` entry of `loop`, the order of
//! the context keys)? If not, the loop runs without the context snapshot.

use crate::ast::{Attr, Node, NodeKind as K};

/// `true` when the loop (sequence, body, else branch) may observe the context bookkeeping,
/// or contains anything this conservative scan does not know.
pub(crate) fn observes_context(node: &Node) -> bool {
    node.attributes()
        .iter()
        .any(|(_, a)| matches!(a, Attr::Node(_)))
        || scan(node)
}

/// Static loop properties referenced by constant `loop.<property>` accesses: one bit per
/// property, bit 7 for any access. An unknown property name selects every property, so the
/// error for it still lists them all.
pub(crate) fn used_loop_fields(node: &Node) -> u8 {
    let mut fields = 0;
    collect_loop_fields(node, &mut fields);
    fields
}

fn collect_loop_fields(node: &Node, fields: &mut u8) {
    if node.kind() == K::GetAttrExpression
        && node.node("node").is_some_and(|inner| {
            inner.kind() == K::ContextVariable && inner.name_attr() == Some("loop")
        })
    {
        *fields |= 1 << 7;
        if let Some(Attr::Str(name)) = node
            .node("attribute")
            .and_then(|attribute| attribute.attr("value"))
        {
            const FIELDS: [&str; 7] = [
                "index0",
                "index",
                "first",
                "revindex0",
                "revindex",
                "length",
                "last",
            ];
            match FIELDS.iter().position(|field| *field == name) {
                Some(index) => *fields |= 1 << index,
                None => *fields = 0xff,
            }
        }
    }
    for (_, child) in node.children() {
        collect_loop_fields(child, fields);
    }
}

fn scan(node: &Node) -> bool {
    let kind = node.kind();
    match kind {
        K::ContextVariable => {
            let name = node.name_attr().unwrap_or_default();
            // `loop` on its own (`loop|length`) or any `_name` reaches the bookkeeping.
            return name == "loop"
                || (name.starts_with('_') && name != "_self" && name != "_charset");
        }
        K::GetAttrExpression => {
            let inner_is_loop = node
                .node("node")
                .is_some_and(|n| n.kind() == K::ContextVariable && n.name_attr() == Some("loop"));
            if inner_is_loop {
                let attr_ok = node.node("attribute").is_some_and(|a| {
                    a.kind() == K::ConstantExpression
                        && matches!(a.attr("value"), Some(Attr::Str(s)) if s != "parent")
                });
                return !attr_ok
                    || node.node("attribute").is_some_and(scan)
                    || node.node("arguments").is_some_and(scan);
            }
        }
        K::IncludeNode | K::EmbedNode if !node.flag("only") => return true,
        K::IncludeNode | K::EmbedNode => {}
        K::FilterExpression
        | K::DefaultFilter
        | K::EscapeFilter
        | K::RawFilter
        | K::FunctionExpression
        | K::EnumCasesFunction
        | K::EnumFunction
        | K::RenderSandboxedFunction
        | K::TestExpression
        | K::ConstantTest
        | K::DefinedTest
        | K::DivisiblebyTest
        | K::EvenTest
        | K::NonStringCoercingInputTest
        | K::NullTest
        | K::OddTest
        | K::SameAsFalseTest
        | K::SameAsTrueTest
        | K::SameasTest
        | K::TrueTest => {
            let needs_context = match node.attr("twig_callable") {
                Some(Attr::Filter(f)) => f.options().needs_context,
                Some(Attr::Function(f)) => f.options().needs_context,
                Some(Attr::Test(t)) => t.options().needs_context,
                _ => false,
            };
            if needs_context {
                return true;
            }
        }
        K::TextNode
        | K::PrintNode
        | K::IfNode
        | K::SetNode
        | K::ForNode
        | K::ForElseNode
        | K::ForLoopNode
        | K::DoNode
        | K::AutoEscapeNode
        | K::BodyNode
        | K::Nodes
        | K::CaptureNode
        | K::WithNode
        | K::ConstantExpression
        | K::EmptyExpression
        | K::LocalVariable
        | K::MacroVariable
        | K::AssignContextVariable
        | K::AssignMacroVariable
        | K::CoalescedValueExpression
        | K::ArrayExpression
        | K::ArrowFunctionExpression
        | K::ConditionalTernary
        | K::MacroReferenceExpression
        | K::ListExpression => {}
        k if k.is_unary() || k.is_binary() => {}
        _ => return true,
    }
    node.children().iter().any(|(_, c)| scan(c))
}
