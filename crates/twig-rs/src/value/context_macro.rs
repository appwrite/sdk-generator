//! The `context!` macro: a render context (an [`Array`](crate::Array)) written like a literal.

/// Builds an [`Array`](crate::Array) from `key => value` pairs; `{ ... }` nests a mapping and
/// `[ ... ]` a list. Values go through [`ToValue`](crate::ToValue) by reference.
///
/// * `context! { title, items }` is `context! { "title" => title, "items" => items }` (use
///   `"type" => type_` for raw identifiers).
/// * `..parent` (last) adds the entries of `parent` whose keys are not set before it.
///
/// ```
/// use twig_rs::{context, Environment};
/// use twig_rs::loader::ArrayLoader;
///
/// let mut env = Environment::new();
/// env.set_loader(ArrayLoader::with_templates([(
///     "t",
///     "{{ title }}: {% for i in items %}{{ i }}{% endfor %} by {{ user.name }} ({{ lang }})",
/// )]));
/// let defaults = context! { "lang" => "en", "title" => "Default" };
/// let title = "Hi";
/// let items = vec![1u8, 2, 3];
/// let ctx = context! {
///     title,
///     items,
///     "user" => { "name" => "Ada" },
///     ..defaults
/// };
/// assert_eq!(env.render("t", ctx)?, "Hi: 123 by Ada (en)");
/// # Ok::<(), twig_rs::Error>(())
/// ```
///
/// A type that only implements `Into<Value>` is not accepted: implement [`ToValue`](crate::ToValue)
/// or convert at the call site.
#[macro_export]
macro_rules! context {
    () => { $crate::Array::new() };
    (@map $a:ident;) => {};
    (@map $a:ident; ..$p:expr $(,)?) => {
        $crate::value::__private::merge_parent(&mut $a, &$p);
    };
    (@map $a:ident; $k:expr => { $($inner:tt)* } $(, $($rest:tt)*)?) => {
        $a.insert_str(&$k, $crate::Value::array($crate::context!($($inner)*)));
        $crate::context!(@map $a; $($($rest)*)?);
    };
    (@map $a:ident; $k:expr => [ $($inner:tt)* ] $(, $($rest:tt)*)?) => {
        $a.insert_str(&$k, $crate::context!(@list $($inner)*));
        $crate::context!(@map $a; $($($rest)*)?);
    };
    (@map $a:ident; $k:expr => $v:expr $(, $($rest:tt)*)?) => {
        $a.insert_str(&$k, $crate::ToValue::to_value(&$v));
        $crate::context!(@map $a; $($($rest)*)?);
    };
    (@map $a:ident; $k:ident $(, $($rest:tt)*)?) => {
        $a.insert_str(stringify!($k), $crate::ToValue::to_value(&$k));
        $crate::context!(@map $a; $($($rest)*)?);
    };
    (@list $($body:tt)*) => {{
        #[allow(unused_mut)]
        let mut items: ::std::vec::Vec<$crate::Value> = ::std::vec::Vec::new();
        $crate::context!(@items items; $($body)*);
        $crate::Value::list(items)
    }};
    (@items $v:ident;) => {};
    (@items $v:ident; { $($inner:tt)* } $(, $($rest:tt)*)?) => {
        $v.push($crate::Value::array($crate::context!($($inner)*)));
        $crate::context!(@items $v; $($($rest)*)?);
    };
    (@items $v:ident; [ $($inner:tt)* ] $(, $($rest:tt)*)?) => {
        $v.push($crate::context!(@list $($inner)*));
        $crate::context!(@items $v; $($($rest)*)?);
    };
    (@items $v:ident; $e:expr $(, $($rest:tt)*)?) => {
        $v.push($crate::ToValue::to_value(&$e));
        $crate::context!(@items $v; $($($rest)*)?);
    };
    ($($body:tt)+) => {{
        #[allow(unused_mut)]
        let mut array = $crate::Array::new();
        $crate::context!(@map array; $($body)+);
        array
    }};
}

#[cfg(test)]
mod tests {
    use crate::{Array, Value};

    #[test]
    fn builds_nested_mappings_and_lists() {
        let a = context! {
            "title" => "Hi",
            "n" => 3,
            "ok" => true,
            "price" => 1.5,
            "none" => Option::<i64>::None,
            "calc" => 1 + 2,
            "items" => [1, "two", [3, 4], { "k" => "v" }],
            "user" => { "name" => "Ada", "tags" => ["x", "y"], },
        };
        assert_eq!(a.len(), 8);
        assert_eq!(a.get_str("title"), Some(&Value::str("Hi")));
        assert_eq!(a.get_str("calc"), Some(&Value::from(3)));
        let Some(Value::Array(user)) = a.get_str("user") else {
            panic!("user is a mapping");
        };
        assert_eq!(user.get_str("name"), Some(&Value::str("Ada")));
        let Some(Value::Array(items)) = a.get_str("items") else {
            panic!("items is a list");
        };
        assert_eq!(items.len(), 4);
    }

    #[test]
    fn empty_and_single_entries() {
        let empty: Array = context! {};
        assert!(empty.is_empty());
        let one = context! { "a" => 1 };
        assert_eq!(one.len(), 1);
        let nested_empty = context! { "a" => {}, "b" => [] };
        assert_eq!(nested_empty.len(), 2);
    }

    #[test]
    fn keys_may_be_expressions_and_values_runtime_data() {
        let name = String::from("dyn");
        let v = vec![Value::from(1), Value::from(2)];
        let a = context! { name.clone() => v.clone(), "len" => v.len() };
        assert_eq!(a.get_str("dyn"), Some(&Value::from(v)));
        assert_eq!(a.get_str("len"), Some(&Value::from(2_usize)));
    }

    #[test]
    fn values_are_borrowed_not_moved() {
        let name = String::from("Ada");
        let tags = vec!["x", "y"];
        let a = context! { "name" => name, "tags" => tags, "again" => [name.len()] };
        assert_eq!(name, "Ada");
        assert_eq!(tags.len(), 2);
        assert_eq!(a.len(), 3);
    }

    #[test]
    fn typed_collections_and_numbers() {
        let a = context! {
            "ids" => vec![1u64, 2],
            "m" => std::collections::BTreeMap::from([("k", 1.5f32)]),
            "u" => 7u8,
            "o" => Some(vec![Some("a"), None]),
        };
        assert_eq!(a.get_str("u"), Some(&Value::Int(7)));
        let Some(Value::Array(ids)) = a.get_str("ids") else {
            panic!("list");
        };
        assert_eq!(ids.len(), 2);
    }

    #[test]
    fn shorthand_keys() {
        let title = "T";
        let count = 3usize;
        let a = context! { title, count };
        assert_eq!(a.get_str("title"), Some(&Value::str("T")));
        assert_eq!(a.get_str("count"), Some(&Value::Int(3)));
        let b = context! { title, "n" => 1, count, };
        assert_eq!(b.len(), 3);
        let c = context! { "n" => 1, title };
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn parent_fills_missing_keys_only() {
        let parent = context! { "a" => 1, "b" => 2 };
        let a = context! { "b" => 20, "c" => 30, ..parent };
        assert_eq!(a.get_str("a"), Some(&Value::Int(1)));
        assert_eq!(a.get_str("b"), Some(&Value::Int(20)));
        assert_eq!(a.get_str("c"), Some(&Value::Int(30)));
        let only = context! { ..parent };
        assert_eq!(only, parent);
        let shared = std::sync::Arc::new(parent.clone());
        let with_arc = context! { "z" => 0, ..shared };
        assert_eq!(with_arc.len(), 3);
        let borrowed = context! { ..&parent, };
        assert_eq!(borrowed.len(), 2);
    }
}
