//! PHP's scalar semantics: truthiness, loose comparison, arithmetic with overflow to float,
//! numeric strings and string conversion. Pinned by `conformance/golden/php-*.golden` (`tools/php-oracle`).

mod arith;
mod compare;
mod convert;
mod error;
mod float;
mod numeric;
mod ops;

pub use arith::{add, bit_and, bit_or, bit_xor, div, floor_div, mul, neg, pos, pow, rem, sub};
pub use compare::{compare, loose_eq, strict_eq};
pub use convert::{to_float, to_int, to_php_string, truthy};
pub use error::PhpError;
pub(crate) use float::float_to_string_into;
pub use float::{float_repr, float_to_string};
pub use numeric::{Num, float_to_int, is_numeric, parse_numeric_prefix};
pub use ops::{BinOp, binary, in_filter};
