//! The abstract syntax tree (`Twig\Node\*`).
//!
//! The AST is public behind the `unstable-ast` feature: its shape follows
//! Twig 3.32 and may change until 1.0.

pub mod calls;
#[cfg(any(feature = "unstable-ast", test))]
pub mod dump;
pub mod expr;
mod kind;
mod node;
mod regex;
pub(crate) mod size;
pub mod stmt;
mod traverser;
pub mod visitors;

pub use kind::NodeKind;
#[cfg_attr(not(feature = "unstable-ast"), allow(unused_imports))]
pub use node::{Attr, LINE_UNKNOWN, Node, NodeCache};
pub use traverser::{NodeTraverser, NodeVisitor, VisitContext};
