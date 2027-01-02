//! Embedded templates (`{% embed %}`): each tag compiles to its own template class in PHP.

use super::template::Template;
use crate::ast::{Attr, Node};
use crate::source::Source;
use std::collections::HashMap;
use std::sync::{Arc, Weak};

/// All embedded templates of one compiled template, by `embed` index (nested ones included).
#[derive(Debug)]
pub(crate) struct EmbedTable {
    templates: HashMap<i64, Arc<Template>>,
}

/// How a template reaches its embedded templates. The root owns the table; embedded templates
/// only borrow it, which keeps the table free of reference cycles.
#[derive(Debug, Clone, Default)]
pub(crate) enum Embeds {
    #[default]
    None,
    Own(Arc<EmbedTable>),
    Shared(Weak<EmbedTable>),
}

impl Embeds {
    /// Estimated heap bytes of the owned embedded templates (the shared view owns nothing).
    pub(crate) fn heap_bytes(&self) -> usize {
        match self {
            Embeds::Own(t) => {
                // map slot + Arc header per entry, then the template itself
                t.templates
                    .values()
                    .map(|e| 3 * std::mem::size_of::<usize>() + e.heap_bytes())
                    .sum()
            }
            _ => 0,
        }
    }

    pub(crate) fn get(&self, index: i64) -> Option<Arc<Template>> {
        match self {
            Embeds::None => None,
            Embeds::Own(t) => t.templates.get(&index).cloned(),
            Embeds::Shared(w) => w.upgrade()?.templates.get(&index).cloned(),
        }
    }
}

/// Moves the `embedded_templates` of `module` (and of the modules nested in them) into `out`.
pub(crate) fn collect_embedded(module: &mut Node, out: &mut Vec<(i64, Node)>) {
    let Some(Attr::Node(list)) = module.remove_attr("embedded_templates") else {
        return;
    };
    for (_, mut embedded) in list.into_children() {
        let index = embedded.attr("index").and_then(Attr::as_int).unwrap_or(0);
        collect_embedded(&mut embedded, out);
        out.push((index, embedded));
    }
}

/// Builds the template for `node` together with its embedded templates (all sharing `source`).
pub(crate) fn build(
    source: Source,
    node: Node,
    deprecations: Vec<crate::deprecation::Deprecation>,
    embedded: Vec<(i64, Node)>,
) -> Arc<Template> {
    let mut root = Template::new(source.clone(), node, deprecations);
    if !embedded.is_empty() {
        let table = Arc::new_cyclic(|weak: &Weak<EmbedTable>| {
            let mut templates = HashMap::new();
            for (index, n) in embedded {
                let mut t = Template::embedded(source.clone(), n, index);
                t.embeds = Embeds::Shared(weak.clone());
                templates.insert(index, Arc::new(t));
            }
            EmbedTable { templates }
        });
        root.embeds = Embeds::Own(table);
    }
    Arc::new(root)
}

#[cfg(test)]
mod tests {
    use crate::Environment;
    use crate::loader::ArrayLoader;

    fn env(index: &str) -> Environment {
        let mut env = Environment::new();
        env.set_loader(ArrayLoader::with_templates([
            ("index", index),
            ("p", "{% block a %}{% endblock %}"),
        ]));
        env
    }

    #[test]
    fn templates_without_embed_have_no_table() {
        let env = env("plain");
        let t = env.load_template("index").unwrap();
        assert!(t.embedded_template(1).is_none());
    }

    #[test]
    fn nested_embeds_are_flattened_into_one_table() {
        let env = env(
            "{% embed 'p' %}{% block a %}{% embed 'p' %}{% endembed %}{% endblock %}{% endembed %}{% embed 'p' %}{% endembed %}",
        );
        let root = env.load_template("index").unwrap();
        for index in 1..=3 {
            let t = root.embedded_template(index).expect("embedded template");
            assert_eq!(t.name(), "index", "embedded templates share the host name");
            assert_eq!(t.index, Some(index));
            // nested lookups go through the shared table
            assert!(t.embedded_template(1).is_some());
        }
        assert!(root.embedded_template(4).is_none());
        assert!(root.node.attr("embedded_templates").is_none());
    }

    #[test]
    fn an_embedded_template_does_not_outlive_its_root_table() {
        let env = env("{% embed 'p' %}{% endembed %}");
        let embedded = env
            .load_template("index")
            .unwrap()
            .embedded_template(1)
            .unwrap();
        env.clear_cache();
        // the root template was dropped with the cache: the shared table is gone
        assert!(embedded.embedded_template(1).is_none());
    }
}
