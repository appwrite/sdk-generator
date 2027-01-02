//! `Twig\TemplateWrapper` as a template value (result of `template_from_string()`).

use super::template::Template;
use crate::value::{Object, Value};
use std::any::Any;
use std::sync::Arc;

/// A loaded template that can be passed around as a value and used as the name argument of
/// `include`, `extends`, `import`, `embed`, ...
#[derive(Debug)]
pub struct TemplateObject {
    pub(crate) tpl: Arc<Template>,
}

impl TemplateObject {
    pub(crate) fn value(tpl: Arc<Template>) -> Value {
        Value::Object(Arc::new(TemplateObject { tpl }))
    }

    pub(crate) fn unwrap(v: &Value) -> Option<Arc<Template>> {
        match v {
            Value::Object(o) => o
                .as_any()
                .downcast_ref::<TemplateObject>()
                .map(|t| t.tpl.clone()),
            _ => None,
        }
    }
}

impl Object for TemplateObject {
    fn type_name(&self) -> &str {
        "Twig\\TemplateWrapper"
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
