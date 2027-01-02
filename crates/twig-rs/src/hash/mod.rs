//! In-house hash functions, so the engine has no third-party runtime dependency.
//!
//! - [`FoldState`]: the hasher behind `Array` (`value::ordmap`).
//! - [`xxh3`]: unseeded XXH3 64/128 bit; must match PHP's `xxh128` bit for bit.
//!
//! See `docs/hashing.md`.

mod fold;
pub(crate) mod xxh3;

pub(crate) use fold::FoldState;

#[cfg(test)]
mod fold_probe_tests;
#[cfg(test)]
mod fold_tests;
