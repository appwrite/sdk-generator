//! Heap size estimate of a compiled template (used by the bounded template cache).

use super::template::Template;
use std::mem::size_of;

/// Fixed per-allocation overhead assumed for each `Arc`/`Vec` block the walk cannot see.
const ALLOC_SLACK: usize = 16;

impl Template {
    /// Estimated heap bytes of this template: node tree, source text, names, deprecations and
    /// every embedded template. Lazily computed interpreter data (`NodeCache`) is not included.
    pub(crate) fn heap_bytes(&self) -> usize {
        let mut total = size_of::<Template>() + ALLOC_SLACK + self.name.capacity();
        // The source is shared with embedded templates: count it once, at the root.
        if self.index.is_none() {
            total += self.source.heap_bytes();
        }
        // The walk sees lengths, not capacities: +1/8 for spare `Vec` capacity, calibrated in
        // `tests/cache_calibration.rs` (the walk alone measured 0.83-0.91 of the real heap).
        let nodes = crate::ast::size::heap_bytes(&self.node);
        total += nodes + nodes / 8;
        for d in &self.deprecations {
            total += size_of::<crate::deprecation::Deprecation>()
                + d.package.capacity()
                + d.version.capacity()
                + d.message.capacity();
        }
        total + self.embeds.heap_bytes()
    }
}
