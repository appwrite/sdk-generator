//! Natives the interpreter may inline.

/// Marks natives the interpreter may inline (it must behave exactly like `run`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Builtin {
    /// Nothing special.
    #[default]
    None,
    /// The core `escape` filter.
    Escape,
}
