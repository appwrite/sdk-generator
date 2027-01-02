//! Native functions of the core extension.

mod constant;
mod cycle;
mod include;
mod max;
mod min;
pub mod range;
mod source;

use crate::runtime::Natives;

pub(super) fn register(n: &mut Natives) {
    range::register(n);
    max::register(n);
    min::register(n);
    cycle::register(n);
    include::register(n);
    source::register(n);
    constant::register(n);
}
