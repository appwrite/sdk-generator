//! Filter metadata of `CoreExtension::getFilters()`.

use crate::ast::NodeKind;
use crate::env::{DeprecatedCallableInfo, Filter};

fn charset(name: &str) -> Filter {
    Filter::new(name).needs_charset()
}

fn sandboxed(name: &str) -> Filter {
    Filter::new(name).needs_environment().needs_is_sandboxed()
}

pub(super) fn filters() -> Vec<Filter> {
    vec![
        Filter::new("date"),
        Filter::new("date_modify"),
        Filter::new("format"),
        Filter::new("replace"),
        Filter::new("number_format"),
        Filter::new("abs"),
        Filter::new("round"),
        Filter::new("url_encode"),
        Filter::new("json_encode"),
        Filter::new("convert_encoding"),
        charset("title"),
        charset("capitalize"),
        charset("upper"),
        charset("lower"),
        Filter::new("striptags"),
        Filter::new("trim"),
        Filter::new("nl2br").pre_escape("html").is_safe(&["html"]),
        Filter::new("spaceless")
            .pre_escape("html")
            .is_safe(&["html"])
            .deprecated(DeprecatedCallableInfo::new("twig/twig", "3.12")),
        Filter::new("join"),
        charset("split"),
        sandboxed("sort"),
        Filter::new("merge"),
        Filter::new("batch"),
        sandboxed("column"),
        sandboxed("filter"),
        sandboxed("map"),
        sandboxed("reduce"),
        sandboxed("find"),
        charset("reverse"),
        charset("shuffle"),
        charset("length"),
        charset("slice"),
        charset("first"),
        charset("last"),
        Filter::new("default").node_class(NodeKind::DefaultFilter),
        Filter::new("keys"),
        Filter::new("invoke"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find<'a>(all: &'a [Filter], name: &str) -> &'a Filter {
        all.iter()
            .find(|f| f.name() == name)
            .expect("filter exists")
    }

    #[test]
    fn registers_every_core_filter() {
        let all = filters();
        assert_eq!(all.len(), 37);
        let mut names: Vec<&str> = all.iter().map(|f| f.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 37, "filter names are unique");
    }

    #[test]
    fn charset_filters() {
        let all = filters();
        for name in [
            "title",
            "capitalize",
            "upper",
            "lower",
            "split",
            "reverse",
            "shuffle",
            "length",
            "slice",
            "first",
            "last",
        ] {
            let f = find(&all, name);
            assert!(f.requires_charset(), "{name}");
            assert!(!f.requires_environment(), "{name}");
        }
    }

    #[test]
    fn sandbox_aware_filters() {
        let all = filters();
        for name in ["sort", "column", "filter", "map", "reduce", "find"] {
            let f = find(&all, name);
            assert!(
                f.requires_environment() && f.requires_is_sandboxed(),
                "{name}"
            );
        }
    }

    #[test]
    fn nl2br_and_spaceless() {
        let all = filters();
        let nl2br = find(&all, "nl2br");
        assert_eq!(nl2br.pre_escape_strategy(), Some("html"));
        assert_eq!(
            nl2br.options().is_safe.as_deref(),
            Some(&["html".to_owned()][..])
        );
        assert!(!nl2br.is_deprecated());
        let spaceless = find(&all, "spaceless");
        assert!(spaceless.is_deprecated());
        let info = spaceless.options().deprecation_info.as_ref().expect("info");
        assert_eq!(
            (info.package.as_str(), info.version.as_str()),
            ("twig/twig", "3.12")
        );
        assert_eq!(info.alt_name, None);
    }

    #[test]
    fn default_uses_its_own_node() {
        let all = filters();
        assert_eq!(find(&all, "default").node_kind(), NodeKind::DefaultFilter);
        assert_eq!(find(&all, "join").node_kind(), NodeKind::FilterExpression);
    }
}
