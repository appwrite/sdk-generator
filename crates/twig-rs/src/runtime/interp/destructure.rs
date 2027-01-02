//! Assignment expressions: `a = b`, `[a, , c] = seq` and `{name, email: mail} = obj`
//! (`SetBinary`, `SequenceDestructuringSetBinary`, `ObjectDestructuringSetBinary`).

use super::Interp;
use crate::ast::expr::array_pairs;
use crate::ast::{Attr, Node, NodeKind as K};
use crate::error::Error;
use crate::runtime::scope::Scope;
use crate::value::{Array, Key, Value};

impl Interp<'_> {
    pub(crate) fn eval_assignment(
        &mut self,
        node: &Node,
        left: &Node,
        right: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        match node.kind() {
            K::SequenceDestructuringSetBinary => {
                self.destructure_sequence(node, left, right, scope)
            }
            K::ObjectDestructuringSetBinary => self.destructure_object(node, left, right, scope),
            _ => {
                let value = self.eval(right, scope)?;
                scope.set(left.name_attr().unwrap_or_default(), value.clone());
                Ok(value)
            }
        }
    }

    /// `CoreExtension::destructureSequence()` / `array_pad()` + list assignment. Draws only as many
    /// items as there are targets, so a lazy generator is not advanced further.
    fn destructure_sequence(
        &mut self,
        node: &Node,
        left: &Node,
        right: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let names: Vec<Option<String>> = array_pairs(left)
            .iter()
            .map(|(_, v)| {
                (v.kind() == K::AssignContextVariable)
                    .then(|| v.name_attr().unwrap_or_default().to_owned())
            })
            .collect();
        let source = self.eval(right, scope)?;
        self.line = node.line();
        let count = names.len();
        let mut items: Vec<Value> = Vec::with_capacity(count);
        let mut padded = None;
        match &source {
            Value::Object(o) => {
                let Some(iter) = o.iterate_lazy() else {
                    return Err(self.destructure_type_error(&source, scope, node.line()));
                };
                items.extend(iter.take(count).map(|(_, v)| v));
            }
            Value::Array(a) => {
                for i in 0..count {
                    items.push(a.get(&Key::Int(i as i64)).cloned().unwrap_or(Value::Null));
                }
                if a.len() < count {
                    let mut p = (**a).clone();
                    for _ in a.len()..count {
                        p.push(Value::Null);
                    }
                    padded = Some(Value::array(p));
                }
            }
            _ => return Err(self.destructure_type_error(&source, scope, node.line())),
        }
        items.resize(count, Value::Null);
        for (name, value) in names.into_iter().zip(items) {
            if let Some(name) = name {
                scope.set(&name, value);
            }
        }
        Ok(padded.unwrap_or(source))
    }

    /// Reads every property with `getAttribute(..., ANY_CALL)`, then assigns. Returns the
    /// list of values read (the value of the PHP list assignment).
    fn destructure_object(
        &mut self,
        node: &Node,
        left: &Node,
        right: &Node,
        scope: &mut Scope,
    ) -> Result<Value, Error> {
        let source = self.eval(right, scope)?;
        let mut values = Vec::new();
        let mut names = Vec::new();
        for (key, var) in array_pairs(left) {
            let prop = match key.attr("value") {
                Some(Attr::Str(s)) => Value::str(s),
                Some(Attr::Int(i)) => Value::Int(*i),
                _ => Value::Null,
            };
            self.line = node.line();
            let v = self.get_attribute(
                &source,
                &prop,
                &[],
                "any",
                false,
                false,
                scope,
                right.line(),
            )?;
            values.push(v);
            names.push(var.name_attr().unwrap_or_default().to_owned());
        }
        for (name, value) in names.iter().zip(&values) {
            scope.set(name, value.clone());
        }
        Ok(Value::array(Array::from_list(values)))
    }

    /// PHP raises a `TypeError` from `array_pad()` for a non-array, non-traversable value.
    fn destructure_type_error(&self, v: &Value, scope: &Scope, line: usize) -> Error {
        self.runtime_error(
            scope,
            format!(
                "array_pad(): Argument #1 ($array) must be of type array, {} given",
                v.type_name()
            ),
            line,
        )
    }
}
