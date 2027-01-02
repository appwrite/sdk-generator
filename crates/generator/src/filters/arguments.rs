use twig_rs::{
    Array, Value,
    value::{Access, php},
};
use utopia_openapi::model::{Operation, Shared};

use crate::{Error, Node, Result, Subject};

/// What a template passes to a filter or function.
#[derive(Debug)]
pub struct Arguments {
    callee: &'static str,
    values: Vec<Value>,
}

impl Arguments {
    pub(super) fn new(callee: &'static str, values: Vec<Value>) -> Self {
        Self { callee, values }
    }

    /// An argument as it is.
    pub fn value(&self, index: usize) -> &Value {
        self.values.get(index).unwrap_or(&Value::Null)
    }

    /// An argument as text, as PHP casts it.
    pub fn text(&self, index: usize) -> Result<String> {
        php::to_php_string(&Access::open(), self.value(index)).map_err(|error| Error::Template(error.into()))
    }

    /// An argument as an integer.
    pub fn integer(&self, index: usize) -> i64 {
        php::to_int(self.value(index))
    }

    /// An argument as a boolean.
    pub fn boolean(&self, index: usize) -> bool {
        php::truthy(self.value(index))
    }

    /// An argument as an array.
    pub fn array(&self, index: usize) -> Result<&Array> {
        self.value(index).as_array().ok_or_else(|| self.invalid("an array"))
    }

    /// An array of texts.
    pub fn texts(&self, index: usize) -> Result<Vec<String>> {
        let text = |value| php::to_php_string(&Access::open(), value).map_err(|error| Error::Template(error.into()));
        self.array(index)?.values().map(text).collect()
    }

    /// An argument that is a part of the document.
    pub fn node(&self, index: usize) -> Result<&Node> {
        Node::of(self.value(index)).ok_or_else(|| self.invalid("a part of the document"))
    }

    /// An argument that is a schema or a parameter.
    pub fn subject(&self, index: usize) -> Result<Subject<'_>> {
        self.node(index)?.subject().ok_or_else(|| self.invalid("a schema or parameter"))
    }

    /// An argument that is an operation.
    pub fn operation(&self, index: usize) -> Result<&Shared<Operation>> {
        match self.node(index)? {
            Node::Operation(operation) => Ok(operation),
            _ => Err(self.invalid("an operation")),
        }
    }

    /// The error of an argument that is something else.
    pub fn invalid(&self, expected: &str) -> Error {
        Error::Template(twig_rs::Error::runtime(format!("{} takes {expected}", self.callee)))
    }
}
