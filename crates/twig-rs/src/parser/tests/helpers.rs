//! Shared helpers for the parser tests.

use crate::ast::dump::dump;
use crate::ast::{Node, NodeKind};
use crate::env::{Autoescape, Environment, EnvironmentOptions};
use crate::error::Error;
use crate::source::Source;

/// Environment options mirroring `['cache' => false, 'autoescape' => false]`.
pub fn plain_options() -> EnvironmentOptions {
    EnvironmentOptions {
        autoescape: Autoescape::Off,
        ..EnvironmentOptions::default()
    }
}

/// `['autoescape' => false, 'optimizations' => 0]`.
pub fn unoptimized_options() -> EnvironmentOptions {
    EnvironmentOptions {
        optimizations: 0,
        ..plain_options()
    }
}

pub fn plain_env() -> Environment {
    Environment::with_options(plain_options())
}

pub fn unoptimized_env() -> Environment {
    Environment::with_options(unoptimized_options())
}

pub fn parse_named(env: &Environment, code: &str, name: &str) -> Result<Node, Error> {
    env.parse(&Source::new(code, name)).map(|m| m.into_node())
}

pub fn module(env: &Environment, code: &str) -> Node {
    match parse_named(env, code, "index") {
        Ok(node) => node,
        Err(e) => panic!("parsing {code:?} failed: {}", e.message()),
    }
}

pub fn parse_error(env: &Environment, code: &str) -> Error {
    match parse_named(env, code, "index") {
        Ok(node) => panic!("expected {code:?} to fail, got:\n{}", dump(&node)),
        Err(e) => e,
    }
}

/// `$module->getNode('body')->getNode('0')`.
pub fn body0(module: &Node) -> &Node {
    child(child(module, "body"), "0")
}

/// `$node->getNode($name)`, panicking with the available keys.
pub fn child<'a>(node: &'a Node, name: &str) -> &'a Node {
    match node.node(name) {
        Some(n) => n,
        None => {
            let keys: Vec<&str> = node.children().iter().map(|(k, _)| k.as_str()).collect();
            panic!(
                "{} has no child {name:?} (children: {keys:?})",
                node.kind().php_name()
            )
        }
    }
}

pub fn first_expr(module: &Node) -> &Node {
    child(body0(module), "expr")
}

pub fn parse_expr(env: &Environment, expr: &str) -> Node {
    let m = module(env, &format!("{{{{ {expr} }}}}"));
    first_expr(&m).clone()
}

pub fn collect(node: &Node, kind: NodeKind, out: &mut Vec<Node>) {
    if node.kind() == kind {
        out.push(node.clone());
    }
    for (_, c) in node.children() {
        collect(c, kind, out);
    }
}

pub fn deprecations(env: &Environment, code: &str) -> Vec<String> {
    match env.parse(&Source::new(code, "index")) {
        Ok(m) => m.deprecations().iter().map(|d| d.to_string()).collect(),
        Err(e) => panic!("parsing {code:?} failed: {}", e.message()),
    }
}

/// Registers bare filters, functions and tests that the registry lacks (only names matter).
pub fn ensure(env: &mut Environment, filters: &[&str], functions: &[&str], tests: &[&str]) {
    use crate::env::{Filter, Function, Test};
    for name in filters {
        if env.filter(name).is_none() {
            env.add_filter(Filter::new(name));
        }
    }
    for name in functions {
        if env.function(name).is_none() {
            env.add_function(Function::new(name));
        }
    }
    for name in tests {
        if env.test(name).is_none() {
            env.add_test(Test::new(name));
        }
    }
}

/// The dump of `node` without the `with_parentheses` bookkeeping, so that
/// `a + (b * c)` and `a + b * c` compare equal.
pub fn dump_flat(node: &Node) -> String {
    dump(node)
        .lines()
        .filter(|l| !l.trim_start().starts_with("attr with_parentheses ="))
        .collect::<Vec<_>>()
        .join("\n")
}

#[track_caller]
pub fn assert_same_ast(actual: &Node, expected: &Node, context: &str) {
    let (a, e) = (dump_flat(actual), dump_flat(expected));
    assert_eq!(
        a, e,
        "{context}\n--- actual ---\n{a}\n--- expected ---\n{e}"
    );
}
