//! The host extension point: anything that is not a scalar, array or markup.

use super::Value;
use crate::error::Error;
use crate::sync::MaybeSendSync;
use std::any::Any;
use std::fmt::Debug;

/// A host object. Every method has a "not supported" default; the engine calls them only through
/// [`Access`](super::Access), which enforces the sandbox policy.
pub trait Object: Any + Debug + MaybeSendSync {
    /// The class name shown in error messages (`Foo\Bar`).
    fn type_name(&self) -> &str;

    /// Downcasting support: return `self`.
    fn as_any(&self) -> &dyn Any;

    /// `$object instanceof $class` for the sandbox policy. The default compares class names
    /// case-insensitively; hosts with class hierarchies override it.
    fn is_instance_of(&self, class: &str) -> bool {
        self.type_name()
            .trim_start_matches('\\')
            .eq_ignore_ascii_case(class.trim_start_matches('\\'))
    }

    /// A readable property (`isset($object->name)`), `None` when absent.
    fn property(&self, _name: &str) -> Option<Value> {
        None
    }

    /// Whether a property exists, for `is defined` and `??`. It must agree with
    /// `property(name).is_some()`, which is what the default does; implementations with
    /// side-effecting getters should override this with a side-effect-free check.
    fn has_property(&self, name: &str) -> bool {
        self.property(name).is_some()
    }

    /// `ArrayAccess`: `None` when the object does not implement it,
    /// `Some(None)` when the offset does not exist.
    fn offset(&self, _key: &Value) -> Option<Option<Value>> {
        None
    }

    /// Whether the object has a method of that name (case-insensitive).
    fn has_method(&self, _name: &str) -> bool {
        false
    }

    /// Whether `name` is only reachable through `__call()` (`is_callable()` but not
    /// `method_exists()`).
    fn is_magic_call(&self, _name: &str) -> bool {
        false
    }

    /// The parameter names of method `name`, for binding named arguments (`None`: unknown).
    fn method_params(&self, _name: &str) -> Option<Vec<String>> {
        None
    }

    /// Whether the class defines `__call()`: `call_method` then accepts any method name.
    fn has_call_magic(&self) -> bool {
        false
    }

    /// Calls method `name`; `None` when it does not exist.
    fn call_method(&self, _name: &str, _args: &[Value]) -> Option<Result<Value, Error>> {
        None
    }

    /// Whether the object implements `Stringable` (has a `__toString()`).
    fn is_stringable(&self) -> bool {
        self.to_php_string().is_some()
    }

    /// The names of the parent classes and implemented interfaces (`class_parents() +
    /// class_implements()`), used for the escaper's safe-class lookup.
    fn parent_types(&self) -> Vec<String> {
        Vec::new()
    }

    /// `__toString`; `None` when the object cannot be converted.
    fn to_php_string(&self) -> Option<Result<String, Error>> {
        None
    }

    /// `iterable`/`Traversable`: the key/value pairs, `None` when not iterable.
    fn iterate(&self) -> Option<Vec<(Value, Value)>> {
        None
    }

    /// A lazy [`iterate`](Object::iterate): early-exiting consumers never advance a generator-like
    /// object past what they need. The default drains `iterate()`.
    fn iterate_lazy(&self) -> Option<Box<dyn Iterator<Item = (Value, Value)> + '_>> {
        self.iterate().map(|pairs| Box::new(pairs.into_iter()) as _)
    }

    /// Ordering against another object for `==` and `<`: `Some(-1 | 0 | 1)`; `None` when the
    /// objects are not comparable (PHP then treats them as different).
    fn compare_to(&self, _other: &dyn Object) -> Option<i32> {
        None
    }

    /// `Countable::count()`.
    fn count(&self) -> Option<usize> {
        None
    }

    /// Calling the object like a function (`Closure`, `__invoke`): `None` when it is not
    /// callable. Arrow-function parameters of `map`, `filter`, `sort` etc. accept such objects.
    fn invoke(&self, _args: &[Value]) -> Option<Result<Value, Error>> {
        None
    }
}
