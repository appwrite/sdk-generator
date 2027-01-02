//! [`ToValue`]: converts a host value to a template [`Value`] by reference (`From` would consume it).

use super::{Array, Markup, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::Arc;

/// Converts `&self` to a [`Value`].
///
/// Implemented for primitives, strings, `Option`, `Vec`, slices, maps, smart pointers, [`Array`],
/// [`Markup`] and [`Value`]; `#[derive(ToValue)]` (feature `derive`) covers structs.
/// Numbers: integers that do not fit an `i64` (`u64`, `usize` above `i64::MAX`) become a
/// float, like PHP's integer overflow. `f32` widens to `f64`. `None` is `null`.
///
/// ```
/// use twig_rs::{ToValue, Value};
/// assert_eq!(vec![1u8, 2].to_value(), Value::list([Value::Int(1), Value::Int(2)]));
/// assert_eq!(Some("x").to_value(), Value::str("x"));
/// assert_eq!(None::<i32>.to_value(), Value::Null);
/// ```
pub trait ToValue {
    /// The template value of `self`.
    fn to_value(&self) -> Value;
}

impl ToValue for Value {
    fn to_value(&self) -> Value {
        self.clone()
    }
}

impl ToValue for Array {
    fn to_value(&self) -> Value {
        Value::array(self.clone())
    }
}

impl ToValue for Markup {
    fn to_value(&self) -> Value {
        Value::Markup(Arc::new(self.clone()))
    }
}

impl ToValue for bool {
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
}

impl ToValue for () {
    fn to_value(&self) -> Value {
        Value::Null
    }
}

macro_rules! int_to_value {
    ($($t:ty),*) => {$(
        impl ToValue for $t {
            fn to_value(&self) -> Value {
                Value::Int(i64::from(*self))
            }
        }
    )*};
}
int_to_value!(i8, i16, i32, i64, u8, u16, u32);

macro_rules! wide_int_to_value {
    ($($t:ty),*) => {$(
        impl ToValue for $t {
            fn to_value(&self) -> Value {
                match i64::try_from(*self) {
                    Ok(i) => Value::Int(i),
                    Err(_) => Value::Float(*self as f64),
                }
            }
        }
    )*};
}
wide_int_to_value!(isize, usize, u64, i128, u128);

impl ToValue for f64 {
    fn to_value(&self) -> Value {
        Value::Float(*self)
    }
}

impl ToValue for f32 {
    fn to_value(&self) -> Value {
        Value::Float(f64::from(*self))
    }
}

impl ToValue for char {
    fn to_value(&self) -> Value {
        Value::str(self.encode_utf8(&mut [0; 4]))
    }
}

impl ToValue for str {
    fn to_value(&self) -> Value {
        Value::Str(Arc::from(self))
    }
}

impl ToValue for String {
    fn to_value(&self) -> Value {
        self.as_str().to_value()
    }
}

impl ToValue for Cow<'_, str> {
    fn to_value(&self) -> Value {
        self.as_ref().to_value()
    }
}

impl<T: ToValue + ?Sized> ToValue for &T {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue + ?Sized> ToValue for &mut T {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue + ?Sized> ToValue for Box<T> {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue + ?Sized> ToValue for Rc<T> {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue + ?Sized> ToValue for Arc<T> {
    fn to_value(&self) -> Value {
        (**self).to_value()
    }
}

impl<T: ToValue> ToValue for Option<T> {
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToValue::to_value)
    }
}

impl<T: ToValue> ToValue for [T] {
    fn to_value(&self) -> Value {
        Value::list(self.iter().map(ToValue::to_value))
    }
}

impl<T: ToValue, const N: usize> ToValue for [T; N] {
    fn to_value(&self) -> Value {
        self.as_slice().to_value()
    }
}

impl<T: ToValue> ToValue for Vec<T> {
    fn to_value(&self) -> Value {
        self.as_slice().to_value()
    }
}

impl<K: AsRef<str>, V: ToValue> ToValue for BTreeMap<K, V> {
    fn to_value(&self) -> Value {
        map_value(self.iter())
    }
}

/// Keys are sorted so that rendering is deterministic.
impl<K: AsRef<str>, V: ToValue, S> ToValue for HashMap<K, V, S> {
    fn to_value(&self) -> Value {
        let mut pairs: Vec<(&K, &V)> = self.iter().collect();
        pairs.sort_by(|a, b| a.0.as_ref().cmp(b.0.as_ref()));
        map_value(pairs.into_iter())
    }
}

fn map_value<'a, K: AsRef<str> + 'a, V: ToValue + 'a>(
    pairs: impl ExactSizeIterator<Item = (&'a K, &'a V)>,
) -> Value {
    let mut array = Array::with_capacity(pairs.len());
    for (k, v) in pairs {
        array.insert_str(k.as_ref(), v.to_value());
    }
    Value::array(array)
}

/// Helpers for `context!` and the derive macros (not public API).
#[doc(hidden)]
pub mod private {
    use super::{Array, ToValue, Value};

    /// `context! { .., ..parent }`: adds the entries of `parent` whose keys are not set yet.
    pub fn merge_parent(into: &mut Array, parent: &impl AsRef<Array>) {
        for (k, v) in parent.as_ref().iter() {
            if !into.contains_key(k) {
                into.insert(k.clone(), v.clone());
            }
        }
    }

    /// `#[twig(flatten)]`: the entries of a field that converts to an array. Existing keys are
    /// overwritten (fields later in the struct win); a field that is not an array adds nothing.
    pub fn flatten(into: &mut Array, field: &impl ToValue) {
        if let Value::Array(inner) = field.to_value() {
            for (k, v) in inner.iter() {
                into.insert(k.clone(), v.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(7u8.to_value(), Value::Int(7));
        assert_eq!((-7i8).to_value(), Value::Int(-7));
        assert_eq!(u32::MAX.to_value(), Value::Int(i64::from(u32::MAX)));
        assert_eq!(5usize.to_value(), Value::Int(5));
        assert_eq!((-5isize).to_value(), Value::Int(-5));
        assert_eq!(u64::MAX.to_value(), Value::Float(u64::MAX as f64));
        assert_eq!((i64::MAX as u64).to_value(), Value::Int(i64::MAX));
        assert_eq!(1.5f32.to_value(), Value::Float(1.5));
        assert_eq!(u128::MAX.to_value().type_name(), "float");
        assert_eq!('é'.to_value(), Value::str("é"));
        assert_eq!(().to_value(), Value::Null);
    }

    #[test]
    fn strings_and_pointers() {
        let s = String::from("a");
        assert_eq!(s.to_value(), Value::str("a"));
        assert_eq!((&&s).to_value(), Value::str("a"));
        assert_eq!(Cow::Borrowed("b").to_value(), Value::str("b"));
        assert_eq!(Box::new(1i32).to_value(), Value::Int(1));
        assert_eq!(Rc::new("r").to_value(), Value::str("r"));
        assert_eq!(Arc::<str>::from("x").to_value(), Value::str("x"));
        assert_eq!(Some(&s).to_value(), Value::str("a"));
        assert_eq!(Some(Some(1u8)).to_value(), Value::Int(1));
        assert_eq!(None::<String>.to_value(), Value::Null);
    }

    #[test]
    fn sequences() {
        let v = vec![vec![1u16], vec![]];
        let want = Value::list([Value::list([Value::Int(1)]), Value::list([])]);
        assert_eq!(v.to_value(), want);
        assert_eq!([[1u16], [2]].to_value().type_name(), "array");
        assert_eq!(
            v[..1].to_value(),
            Value::list([Value::list([Value::Int(1)])])
        );
        assert_eq!(vec![Value::Null].to_value(), Value::list([Value::Null]));
    }

    #[test]
    fn maps_are_ordered_and_normalise_keys() {
        let mut h: HashMap<String, i32> = HashMap::new();
        h.insert("b".into(), 2);
        h.insert("a".into(), 1);
        h.insert("10".into(), 0);
        let Value::Array(a) = h.to_value() else {
            panic!("an array");
        };
        let keys: Vec<String> = a.keys().map(ToString::to_string).collect();
        assert_eq!(keys, ["10", "a", "b"]);
        let b: BTreeMap<&str, Option<bool>> = BTreeMap::from([("x", Some(true)), ("y", None)]);
        let Value::Array(a) = b.to_value() else {
            panic!("an array");
        };
        assert_eq!(a.get_str("x"), Some(&Value::Bool(true)));
        assert_eq!(a.get_str("y"), Some(&Value::Null));
    }

    #[test]
    fn engine_types_and_helpers() {
        let mut parent = Array::new();
        parent.insert_str("p", Value::Int(1));
        parent.insert_str("q", Value::Int(2));
        let mut a = Array::new();
        a.insert_str("q", Value::Int(9));
        private::merge_parent(&mut a, &parent);
        assert_eq!(a.get_str("q"), Some(&Value::Int(9)));
        assert_eq!(a.get_str("p"), Some(&Value::Int(1)));
        private::flatten(&mut a, &parent);
        assert_eq!(a.get_str("q"), Some(&Value::Int(2)));
        private::flatten(&mut a, &5);
        assert_eq!(a.len(), 2);
        assert!(parent.to_value().as_array().is_some());
        assert_eq!(Value::Int(3).to_value(), Value::Int(3));
        assert_eq!(Markup::new("m").to_value().as_str(), Some("m"));
    }
}
