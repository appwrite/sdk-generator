//! Port of `tests/TokenParser/TypesTokenParserTest.php`.

use super::helpers::*;
use crate::ast::{Attr, Node};

fn mapping(node: &Node) -> Vec<Row> {
    let Some(Attr::Map(entries)) = node.attr("mapping") else {
        panic!("TypesNode without a mapping: {node:?}")
    };
    entries
        .iter()
        .map(|(name, spec)| {
            let Attr::Map(fields) = spec else {
                panic!("bad spec {spec:?}")
            };
            let ty = fields
                .iter()
                .find(|(k, _)| k == "type")
                .and_then(|(_, v)| v.as_str());
            let optional = fields
                .iter()
                .find(|(k, _)| k == "optional")
                .and_then(|(_, v)| v.as_bool());
            (name.clone(), ty.unwrap().to_owned(), optional.unwrap())
        })
        .collect()
}

type Row = (String, String, bool);

fn row(name: &str, ty: &str, optional: bool) -> Row {
    (name.to_owned(), ty.to_owned(), optional)
}

#[test]
fn mapping_parsing() {
    let rows: Vec<(&str, &str, Vec<Row>)> = vec![
        ("empty mapping", "{% types {} %}", vec![]),
        (
            "simple",
            "{% types {foo: \"bar\"} %}",
            vec![row("foo", "bar", false)],
        ),
        (
            "trailing comma",
            "{% types {foo: \"bar\",} %}",
            vec![row("foo", "bar", false)],
        ),
        (
            "optional name",
            "{% types {foo?: \"bar\"} %}",
            vec![row("foo", "bar", true)],
        ),
        (
            "multiple pairs, duplicate values",
            "{% types {foo: \"foo\", bar?: \"foo\", baz: \"baz\"} %}",
            vec![
                row("foo", "foo", false),
                row("bar", "foo", true),
                row("baz", "baz", false),
            ],
        ),
        (
            "without {} enclosing",
            "{% types foo: \"foo\", bar: \"bar\" %}",
            vec![row("foo", "foo", false), row("bar", "bar", false)],
        ),
        (
            "documentation comments before types",
            "{% types {\n## The foo variable\n## Used by the header\nfoo: \"bar\"\n} %}",
            vec![row("foo", "bar", false)],
        ),
        (
            "inline documentation comments",
            "{% types {\n## The foo variable\nfoo: \"foo\",\n## The bar variable\nbar?: \"bar\",\n} %}",
            vec![row("foo", "foo", false), row("bar", "bar", true)],
        ),
        (
            "regular comments",
            "{% types {\n# Not documentation\nfoo: \"bar\",\n} %}",
            vec![row("foo", "bar", false)],
        ),
    ];
    let env = plain_env();
    for (name, template, expected) in rows {
        let m = module(&env, template);
        assert_eq!(mapping(body0(&m)), expected, "{name}");
    }
}

#[test]
fn documentation_is_attached_to_type_nodes() {
    let env = plain_env();
    let m = module(
        &env,
        "{% types {\n## The foo variable\nfoo: 'foo',\n## The bar variable\nbar?: 'bar',\n} %}",
    );
    let types = body0(&m);
    assert_eq!(
        child(types, "foo").documentation(),
        Some("The foo variable")
    );
    assert_eq!(child(types, "foo").line(), 3);
    assert_eq!(
        child(types, "bar").documentation(),
        Some("The bar variable")
    );
    assert_eq!(child(types, "bar").line(), 5);
}
