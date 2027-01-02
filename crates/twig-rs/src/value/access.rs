//! The single chokepoint for host-object access (plan risk 12): `to_string`, attribute reads and
//! method calls on [`Object`]s go through [`Access`], which consults the sandbox [`Policy`] first.

use super::php::PhpError;
use super::{Object, Value};
use crate::error::Error;
use crate::sync::MaybeSendSync;

/// The security policy consulted before touching a host object.
pub trait Policy: MaybeSendSync {
    /// Fails when calling `method` on `object` is not allowed.
    fn check_method_allowed(&self, _object: &dyn Object, _method: &str) -> Result<(), Error> {
        Ok(())
    }

    /// Fails when reading `property` of `object` is not allowed.
    fn check_property_allowed(&self, _object: &dyn Object, _property: &str) -> Result<(), Error> {
        Ok(())
    }

    /// Called before `__toString` runs on an object.
    fn check_to_string_allowed(&self, _object: &dyn Object) -> Result<(), Error> {
        Ok(())
    }
}

/// Mediates every operation that may reach host code.
#[derive(Clone, Copy, Default)]
pub struct Access<'a> {
    policy: Option<&'a dyn Policy>,
}

impl<'a> Access<'a> {
    /// No sandbox: everything is allowed.
    pub fn open() -> Access<'static> {
        Access { policy: None }
    }

    /// An accessor that consults `policy` before touching objects.
    pub fn with_policy(policy: &'a dyn Policy) -> Self {
        Access {
            policy: Some(policy),
        }
    }

    /// Whether a policy is attached.
    pub fn is_sandboxed(&self) -> bool {
        self.policy.is_some()
    }

    /// `__toString`, subject to the policy.
    pub fn object_to_string(&self, o: &dyn Object) -> Result<String, PhpError> {
        if let Some(p) = self.policy {
            p.check_to_string_allowed(o)?;
        }
        match o.to_php_string() {
            Some(r) => Ok(r?),
            None => Err(PhpError::exception(
                "Error",
                format!(
                    "Object of class {} could not be converted to string",
                    o.type_name()
                ),
            )),
        }
    }

    /// `__toString` when supported by `o`, consulting the policy before invoking host code.
    pub fn try_object_to_string(&self, o: &dyn Object) -> Result<Option<String>, Error> {
        if let Some(p) = self.policy {
            p.check_to_string_allowed(o)?;
        }
        o.to_php_string().transpose()
    }

    /// `checkPropertyAllowed()`: a no-op without a policy.
    pub fn check_property_allowed(&self, o: &dyn Object, name: &str) -> Result<(), Error> {
        match self.policy {
            Some(p) => p.check_property_allowed(o, name),
            None => Ok(()),
        }
    }

    /// `checkMethodAllowed()`: a no-op without a policy.
    pub fn check_method_allowed(&self, o: &dyn Object, name: &str) -> Result<(), Error> {
        match self.policy {
            Some(p) => p.check_method_allowed(o, name),
            None => Ok(()),
        }
    }

    /// Reads a property after the policy check.
    pub fn property(&self, o: &dyn Object, name: &str) -> Result<Option<Value>, Error> {
        self.check_property_allowed(o, name)?;
        Ok(o.property(name))
    }

    /// Whether a property exists, after the policy check.
    pub fn has_property(&self, o: &dyn Object, name: &str) -> Result<bool, Error> {
        self.check_property_allowed(o, name)?;
        Ok(o.has_property(name))
    }

    /// Whether `o` has a callable method `name`.
    pub fn has_method(&self, o: &dyn Object, name: &str) -> bool {
        o.has_method(name)
    }

    /// Calls a method after the policy check; `None` when the method does not exist.
    pub fn call_method(
        &self,
        o: &dyn Object,
        name: &str,
        args: &[Value],
    ) -> Result<Option<Value>, Error> {
        if !o.has_method(name) && !o.has_call_magic() {
            return Ok(None);
        }
        if let Some(p) = self.policy {
            p.check_method_allowed(o, name)?;
        }
        o.call_method(name, args).transpose()
    }

    /// Calls an object as a function after checking the `__invoke` method policy.
    pub fn invoke(&self, o: &dyn Object, args: &[Value]) -> Result<Option<Value>, Error> {
        self.check_method_allowed(o, "__invoke")?;
        o.invoke(args).transpose()
    }

    /// `ArrayAccess` read; see [`Object::offset`].
    pub fn offset(&self, o: &dyn Object, key: &Value) -> Option<Option<Value>> {
        o.offset(key)
    }

    /// The key/value pairs of an iterable object.
    pub fn iterate(&self, o: &dyn Object) -> Option<Vec<(Value, Value)>> {
        o.iterate()
    }

    /// Like [`Access::iterate`] for consumers that stop early (see [`Object::iterate_lazy`]).
    pub(crate) fn iterate_lazy<'o>(
        &self,
        o: &'o dyn Object,
    ) -> Option<Box<dyn Iterator<Item = (Value, Value)> + 'o>> {
        o.iterate_lazy()
    }

    /// The `count()` of a countable object.
    pub fn count(&self, o: &dyn Object) -> Option<usize> {
        o.count()
    }
}
