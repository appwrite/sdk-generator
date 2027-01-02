mod arguments;
mod shared;

pub use arguments::Arguments;
pub(crate) use shared::{WHITESPACE, trim, wrap};

use std::sync::Arc;

use twig_rs::{
    Value,
    env::{Extension, Filter, Function},
    runtime::{Natives, Params},
};

use crate::{Api, Result};

type Run = Arc<dyn Fn(&Api, &Arguments) -> Result<Value> + Send + Sync>;

/// The filters and functions of the templates.
#[derive(Clone)]
pub struct Filters {
    api: Arc<Api>,
    entries: Vec<Entry>,
    functions: Vec<Entry>,
}

#[derive(Clone)]
struct Entry {
    name: &'static str,
    parameters: Params,
    safe: bool,
    run: Run,
}

impl Entry {
    fn call(&self, api: &Api, values: Vec<Value>) -> std::result::Result<Value, twig_rs::Error> {
        (self.run)(api, &Arguments::new(self.name, values)).map_err(|error| match error {
            crate::Error::Template(error) => error,
            error => twig_rs::Error::runtime(error.to_string()),
        })
    }
}

impl Filters {
    /// The filters that every language has, with those only one has.
    pub fn new(api: Arc<Api>) -> Self {
        let mut filters = Self { api: api.clone(), entries: Vec::new(), functions: Vec::new() };
        shared::add(&mut filters);
        api.language.add_filters(&mut filters);
        filters
    }

    /// Adds a filter whose result is escaped for HTML.
    pub fn add(
        &mut self,
        name: &'static str,
        parameters: &[&'static str],
        run: impl Fn(&Api, &Arguments) -> Result<Value> + Send + Sync + 'static,
    ) {
        self.insert(name, parameters.iter().fold(Params::new(), |list, name| list.req(name)), false, run);
    }

    /// Adds a filter whose result is printed as it is.
    pub fn add_safe(
        &mut self,
        name: &'static str,
        parameters: &[&'static str],
        run: impl Fn(&Api, &Arguments) -> Result<Value> + Send + Sync + 'static,
    ) {
        self.insert(name, parameters.iter().fold(Params::new(), |list, name| list.req(name)), true, run);
    }

    /// Adds a filter with optional parameters.
    pub fn insert(
        &mut self,
        name: &'static str,
        parameters: Params,
        safe: bool,
        run: impl Fn(&Api, &Arguments) -> Result<Value> + Send + Sync + 'static,
    ) {
        self.entries.push(Entry { name, parameters, safe, run: Arc::new(run) });
    }

    /// Adds a function, whose result is escaped for HTML unless it is `safe`.
    pub fn add_function(
        &mut self,
        name: &'static str,
        parameters: &[&'static str],
        safe: bool,
        run: impl Fn(&Api, &Arguments) -> Result<Value> + Send + Sync + 'static,
    ) {
        let parameters = parameters.iter().fold(Params::new(), |list, name| list.req(name));
        self.functions.push(Entry { name, parameters, safe, run: Arc::new(run) });
    }
}

impl Extension for Filters {
    fn name(&self) -> &str {
        "sdk"
    }

    fn filters(&self) -> Vec<Filter> {
        self.entries
            .iter()
            .map(|entry| {
                let filter = Filter::new(entry.name);
                if entry.safe { filter.is_safe(&["html"]) } else { filter }
            })
            .collect()
    }

    fn functions(&self) -> Vec<Function> {
        self.functions
            .iter()
            .map(|entry| {
                let function = Function::new(entry.name);
                if entry.safe { function.is_safe(&["html"]) } else { function }
            })
            .collect()
    }

    fn register_natives(&self, natives: &mut Natives) {
        for entry in self.entries.clone() {
            let api = self.api.clone();
            natives.filter(entry.name, entry.parameters.clone(), move |_, values| entry.call(&api, values));
        }
        for entry in self.functions.clone() {
            let api = self.api.clone();
            natives.function(entry.name, entry.parameters.clone(), move |_, values| entry.call(&api, values));
        }
    }
}
