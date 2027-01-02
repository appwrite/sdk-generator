use super::{DerivedTemplate, TemplateDesc};
use crate::error::Error;
use crate::loader::Loader;
use crate::source::Source;

/// A loader over derived templates, so other templates can `include`/`extends` them by name
/// (`#[template(name = "...")]`, default the `path` as written). Combine via a `ChainLoader`.
///
/// ```
/// use twig_rs::derive::TemplateSet;
/// use twig_rs::loader::{ArrayLoader, ChainLoader};
/// use twig_rs::{Environment, Template, ToValue, context};
///
/// #[derive(ToValue, Template)]
/// #[template(source = "<b>{{ name }}</b>", name = "partials/name.twig")]
/// struct Name { name: String }
///
/// let chain = ChainLoader::new();
/// chain.add_loader(ArrayLoader::with_templates([("page.twig", "{% include 'partials/name.twig' %}!")]));
/// chain.add_loader(TemplateSet::new().with::<Name>());
/// let mut env = Environment::new();
/// env.set_loader(chain);
/// assert_eq!(env.render("page.twig", context! { "name" => "x" })?, "<b>x</b>!");
/// # Ok::<(), twig_rs::Error>(())
/// ```
#[derive(Debug, Default)]
pub struct TemplateSet {
    entries: Vec<&'static TemplateDesc>,
}

impl TemplateSet {
    /// An empty set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the template of `T`. When two entries share a name, the first wins.
    #[must_use]
    pub fn with<T: DerivedTemplate>(self) -> Self {
        self.with_desc(T::template())
    }

    /// Adds a template description.
    #[must_use]
    pub fn with_desc(mut self, desc: &'static TemplateDesc) -> Self {
        self.entries.push(desc);
        self
    }

    fn find(&self, name: &str) -> Option<&'static TemplateDesc> {
        self.entries.iter().copied().find(|d| d.name() == name)
    }
}

impl Loader for TemplateSet {
    fn source(&self, name: &str) -> Result<Source, Error> {
        self.find(name)
            .map(TemplateDesc::source)
            .ok_or_else(|| Error::loader(format!("Template \"{name}\" is not defined.")))
    }

    fn exists(&self, name: &str) -> bool {
        self.find(name).is_some()
    }

    fn is_fresh(&self, name: &str, time: i64) -> Result<bool, Error> {
        match self.find(name) {
            Some(d) => Ok(d.is_fresh(time)),
            None => Err(Error::loader(format!(
                "Template \"{name}\" is not defined."
            ))),
        }
    }
}
