//! Resource limits (`Environment::set_limits`): protection against hostile templates.
//!
//! Nesting, range growth, value depth, and regex backtracking have finite defaults; other budgets
//! default to unlimited and can be lowered by hosts running untrusted templates.

/// The limits of one [`Environment`](super::Environment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum nesting of expressions (parentheses, literals, operator and filter chains) and of
    /// tags in the parser. Exceeding it is a `SyntaxError`.
    pub max_nesting: usize,
    /// Maximum number of executed statements, loop iterations and calls in one render
    /// (`u64::MAX`: unlimited). Exceeding it is a `RuntimeError`.
    pub max_steps: u64,
    /// Maximum number of backtracking steps for the `matches` operator (default 1,000,000).
    pub max_regex_backtracks: usize,
    /// Maximum number of bytes a render may echo, including captured sections
    /// (`usize::MAX`: unlimited).
    pub max_output_bytes: usize,
    /// Maximum number of elements `range()` may create.
    pub max_range_elements: usize,
    /// Maximum nesting of arrays built by array literals.
    pub max_value_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nesting: 128,
            max_steps: u64::MAX,
            max_regex_backtracks: 1_000_000,
            max_output_bytes: usize::MAX,
            max_range_elements: 10_000_000,
            max_value_depth: 128,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_only_bound_nesting_and_range() {
        let l = Limits::default();
        assert_eq!(l.max_steps, u64::MAX);
        assert_eq!(l.max_regex_backtracks, 1_000_000);
        assert_eq!(l.max_output_bytes, usize::MAX);
        assert!(l.max_nesting > 0 && l.max_range_elements == 10_000_000);
    }
}
