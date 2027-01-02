use crate::ast::{Attr, Node, NodeKind as K};

/// The first line each tag, filter, function and test is used on (insertion ordered).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Usage {
    pub tags: Vec<(String, usize)>,
    pub filters: Vec<(String, usize)>,
    pub functions: Vec<(String, usize)>,
    pub tests: Vec<(String, usize)>,
}

fn record(list: &mut Vec<(String, usize)>, name: &str, line: usize) {
    if !list.iter().any(|(n, _)| n == name) {
        list.push((name.to_owned(), line));
    }
}

fn names(list: &[(String, usize)]) -> Vec<String> {
    list.iter().map(|(n, _)| n.clone()).collect()
}

fn line_of(list: &[(String, usize)], name: &str) -> Option<usize> {
    list.iter().find(|(n, _)| n == name).map(|(_, l)| *l)
}

impl Usage {
    /// Walks a `ModuleNode` in the order PHP's traverser does.
    pub(crate) fn collect(module: &Node) -> Usage {
        let mut usage = Usage::default();
        for (_, child) in module.children() {
            usage.visit(child);
        }
        usage
    }

    pub(crate) fn tag_names(&self) -> Vec<String> {
        names(&self.tags)
    }

    pub(crate) fn filter_names(&self) -> Vec<String> {
        names(&self.filters)
    }

    pub(crate) fn function_names(&self) -> Vec<String> {
        names(&self.functions)
    }

    pub(crate) fn test_names(&self) -> Vec<String> {
        names(&self.tests)
    }

    pub(crate) fn tag_line(&self, name: &str) -> Option<usize> {
        line_of(&self.tags, name)
    }

    /// The line of `name` among the filters, functions or tests (whichever kind raised the error).
    pub(crate) fn line_for(&self, detail: &crate::error::SecurityDetail) -> Option<usize> {
        use crate::error::SecurityDetail as D;
        match detail {
            D::Tag(n) => line_of(&self.tags, n),
            D::Filter(n) => line_of(&self.filters, n),
            D::Function(n) => line_of(&self.functions, n),
            D::Test(n) => line_of(&self.tests, n),
            _ => None,
        }
    }

    fn visit(&mut self, node: &Node) {
        let line = node.line();
        if let Some(tag) = node.tag().filter(|t| !t.is_empty()) {
            record(&mut self.tags, tag, line);
        }
        let kind = node.kind();
        let name = node.name_attr().unwrap_or_default();
        if kind.is_filter() && !always_allowed(node) {
            record(&mut self.filters, name, line);
        }
        if kind.is_function() && !always_allowed(node) {
            record(&mut self.functions, name, line);
        }
        if kind.is_test() && !always_allowed(node) {
            record(&mut self.tests, name, line);
        }
        if let Some(Attr::Str(original)) = node.attr("sandboxed_function_name") {
            let always = matches!(
                node.attr("sandboxed_function"),
                Some(Attr::Function(f)) if f.is_always_allowed_in_sandbox()
            );
            if !always {
                record(&mut self.functions, original, line);
            }
        }
        if kind == K::RangeBinary {
            record(&mut self.functions, "range", line);
        }
        for (_, child) in node.children() {
            self.visit(child);
        }
    }
}

/// `isAlwaysAllowedInSandbox()` of the node's callable (`false` without one).
fn always_allowed(node: &Node) -> bool {
    match node.attr("twig_callable") {
        Some(Attr::Filter(f)) => f.is_always_allowed_in_sandbox(),
        Some(Attr::Function(f)) => f.is_always_allowed_in_sandbox(),
        Some(Attr::Test(t)) => t.is_always_allowed_in_sandbox(),
        _ => false,
    }
}
