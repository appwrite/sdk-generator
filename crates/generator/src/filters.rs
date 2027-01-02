mod arguments;
mod shared;

pub use arguments::Arguments;

use std::sync::Arc;

use twig_rs::{
    Value,
    env::{Extension, Filter},
    runtime::{Natives, Params},
};

use crate::{Api, Result};

type Run = Arc<dyn Fn(&Api, &Arguments) -> Result<Value> + Send + Sync>;

/// The filters of the templates.
#[derive(Clone)]
pub struct Filters {
    api: Arc<Api>,
    entries: Vec<Entry>,
}

#[derive(Clone)]
struct Entry {
    name: &'static str,
    parameters: Params,
    safe: bool,
    run: Run,
}

impl Filters {
    /// The filters that every language has, with those only one has.
    pub fn new(api: Arc<Api>) -> Self {
        let mut filters = Self { api: api.clone(), entries: Vec::new() };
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

    fn register_natives(&self, natives: &mut Natives) {
        for Entry { name, parameters, run, .. } in self.entries.clone() {
            let api = self.api.clone();
            natives.filter(name, parameters, move |_, values| {
                run(&api, &Arguments::new(name, values)).map_err(|error| match error {
                    crate::Error::Template(error) => error,
                    error => twig_rs::Error::runtime(error.to_string()),
                })
            });
        }
    }
}
