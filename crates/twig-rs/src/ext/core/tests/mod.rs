//! Native tests of the core extension (`empty`, `iterable`, `sequence`, `mapping`).

mod empty;
mod iterable;
mod mapping;
mod sequence;

pub(crate) use empty::is_empty;

use crate::runtime::Natives;

pub(super) fn register(n: &mut Natives) {
    empty::register(n);
    iterable::register(n);
    sequence::register(n);
    mapping::register(n);
}
