//! `enum()` and `enum_cases()`: PHP enums provided by the host.
//! The engine has no reflection, so hosts register enums with
//! [`Environment::register_enum`](crate::Environment::register_enum).

mod compile;
mod natives;

pub(crate) use compile::check as check_enum_calls;
pub(super) use natives::register;

use crate::value::{Array, Object, Value};
use std::any::Any;
use std::sync::Arc;

/// A registered enum: its class name and its cases in declaration order.
#[derive(Debug, Clone)]
pub struct EnumDef {
    class: String,
    cases: Vec<(String, Option<Value>)>,
}

impl EnumDef {
    /// `class` without a leading backslash; a case value of `None` makes it a unit case.
    pub fn new(class: &str, cases: Vec<(String, Option<Value>)>) -> Self {
        Self {
            class: class.trim_start_matches('\\').to_owned(),
            cases,
        }
    }

    /// The enum class name.
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `$enum::cases()`.
    pub fn cases(self: &Arc<Self>) -> Vec<Value> {
        (0..self.cases.len())
            .map(|i| {
                Value::Object(Arc::new(EnumCase {
                    def: self.clone(),
                    index: i,
                }))
            })
            .collect()
    }
}

/// One enum case.
#[derive(Debug)]
pub struct EnumCase {
    def: Arc<EnumDef>,
    index: usize,
}

impl EnumCase {
    /// The case name.
    pub fn name(&self) -> &str {
        &self.def.cases[self.index].0
    }
}

impl Object for EnumCase {
    fn type_name(&self) -> &str {
        &self.def.class
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn parent_types(&self) -> Vec<String> {
        let mut parents = vec!["UnitEnum".to_owned()];
        if self.def.cases.iter().any(|(_, v)| v.is_some()) {
            parents.push("BackedEnum".to_owned());
        }
        parents
    }

    fn property(&self, name: &str) -> Option<Value> {
        let (case_name, value) = &self.def.cases[self.index];
        match name {
            "name" => Some(Value::from(case_name.as_str())),
            "value" => value.clone(),
            other => self
                .def
                .cases
                .iter()
                .position(|(n, _)| n == other)
                .map(|i| {
                    Value::Object(Arc::new(EnumCase {
                        def: self.def.clone(),
                        index: i,
                    }))
                }),
        }
    }

    fn has_method(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case("cases")
    }

    fn call_method(
        &self,
        name: &str,
        _args: &[Value],
    ) -> Option<Result<Value, crate::error::Error>> {
        name.eq_ignore_ascii_case("cases")
            .then(|| Ok(Value::array(Array::from_list(self.def.cases()))))
    }

    fn compare_to(&self, other: &dyn Object) -> Option<i32> {
        let o = other.as_any().downcast_ref::<EnumCase>()?;
        (Arc::ptr_eq(&self.def, &o.def) || self.def.class == o.def.class)
            .then(|| i32::from(self.index != o.index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backed() -> Arc<EnumDef> {
        Arc::new(EnumDef::new(
            "\\App\\Suit",
            vec![
                ("Hearts".to_owned(), Some(Value::str("H"))),
                ("Spades".to_owned(), Some(Value::str("S"))),
            ],
        ))
    }

    #[test]
    fn cases_expose_name_value_and_siblings() {
        let def = backed();
        assert_eq!(def.class(), "App\\Suit");
        let cases = def.cases();
        let Value::Object(first) = &cases[0] else {
            panic!("object")
        };
        assert_eq!(first.type_name(), "App\\Suit");
        assert_eq!(first.property("name"), Some(Value::str("Hearts")));
        assert_eq!(first.property("value"), Some(Value::str("H")));
        assert_eq!(first.parent_types(), ["UnitEnum", "BackedEnum"]);
        let Some(Value::Object(spades)) = first.property("Spades") else {
            panic!("case")
        };
        assert_eq!(spades.property("name"), Some(Value::str("Spades")));
        assert!(first.property("Clubs").is_none());
        assert!(first.has_method("CASES") && !first.has_method("from"));
        let all = first.call_method("cases", &[]).and_then(Result::ok);
        assert_eq!(
            all.as_ref().and_then(Value::as_array).map(Array::len),
            Some(2)
        );
        assert!(first.call_method("from", &[]).is_none());
        assert_eq!(first.compare_to(&*spades), Some(1));
        assert_eq!(first.compare_to(first.as_ref()), Some(0));
    }

    fn compile_error(template: &str) -> Option<String> {
        let mut env = crate::Environment::new();
        env.register_enum("E", vec![("A".to_owned(), None)]);
        env.register_enum("Empty", vec![]);
        env.compile_for_test(template).err().map(|e| e.to_string())
    }

    #[test]
    fn constant_enum_names_are_checked_at_compile_time() {
        assert_eq!(
            compile_error("{{ enum('E').A.name }}{{ enum_cases('E')|length }}"),
            None
        );
        assert_eq!(compile_error("{{ enum(x) }}{{ enum('E', 1) }}"), None);
        assert_eq!(
            compile_error("{{ enum(13) }}").as_deref(),
            Some(
                "The first argument of the \"enum\" function must be a string in \"t.twig\" at line 1."
            )
        );
        assert_eq!(
            compile_error("{{ enum_cases('Nope') }}").as_deref(),
            Some(
                "The first argument of the \"enum_cases\" function must be the name of an enum, \"Nope\" given in \"t.twig\" at line 1."
            )
        );
        assert_eq!(
            compile_error("{{ enum('Empty') }}").as_deref(),
            Some(
                "The first argument of the \"enum\" function must be a non-empty enum, \"Empty\" given in \"t.twig\" at line 1."
            )
        );
    }

    #[test]
    fn unit_enums_have_no_value() {
        let def = Arc::new(EnumDef::new("U", vec![("A".to_owned(), None)]));
        let cases = def.cases();
        let Value::Object(a) = &cases[0] else {
            panic!("object")
        };
        assert_eq!(a.property("value"), None);
        assert_eq!(a.parent_types(), ["UnitEnum"]);
        let other = Arc::new(EnumDef::new("V", vec![("A".to_owned(), None)]));
        let Value::Object(b) = &other.cases()[0] else {
            panic!("object")
        };
        assert_eq!(a.compare_to(&**b), None);
        assert_eq!(
            a.as_any().downcast_ref::<EnumCase>().map(EnumCase::name),
            Some("A")
        );
    }
}
