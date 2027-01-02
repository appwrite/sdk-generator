//! Native filters of the core and escaper extensions.

mod arrows;
mod batch;
mod capitalize;
mod column;
mod default;
mod escape;
mod first;
mod format;
mod invoke;
mod join;
mod json_encode;
mod keys;
mod last;
mod length;
mod lower;
mod merge;
mod nl2br;
mod number_format;
mod raw;
mod replace;
mod reverse;
mod slice;
mod sort;
mod spaceless;
mod split;
mod striptags;
mod title;
mod trim;
mod upper;
mod url_encode;

use crate::runtime::Natives;

pub(super) fn register(n: &mut Natives) {
    arrows::register(n);
    batch::register(n);
    capitalize::register(n);
    column::register(n);
    default::register(n);
    escape::register(n);
    first::register(n);
    format::register(n);
    invoke::register(n);
    join::register(n);
    json_encode::register(n);
    keys::register(n);
    last::register(n);
    length::register(n);
    lower::register(n);
    merge::register(n);
    nl2br::register(n);
    number_format::register(n);
    raw::register(n);
    replace::register(n);
    reverse::register(n);
    slice::register(n);
    sort::register(n);
    spaceless::register(n);
    split::register(n);
    striptags::register(n);
    title::register(n);
    trim::register(n);
    upper::register(n);
    url_encode::register(n);
}
