//! `Twig\FileExtensionEscapingStrategy`.

/// Guesses the autoescaping strategy from a template name: `None` disables escaping.
pub fn guess_strategy(name: &str) -> Option<String> {
    if name.ends_with('/') || name.ends_with('\\') {
        return Some("html".into());
    }
    let name = name.strip_suffix(".twig").unwrap_or(name);
    // `pathinfo(PATHINFO_EXTENSION)`: the text after the last dot of the base name.
    let base = name.rsplit('/').next().unwrap_or(name);
    let ext = base.rsplit_once('.').map_or("", |(_, e)| e);
    match ext {
        "js" | "json" => Some("js".into()),
        "css" => Some("css".into()),
        "txt" => None,
        _ => Some("html".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `FileExtensionEscapingStrategyTest::getGuessData()`.
    #[test]
    fn upstream_table() {
        let cases: &[(&str, Option<&str>)] = &[
            ("foo", Some("html")),
            ("foo.html", Some("html")),
            ("foo.html.twig", Some("html")),
            ("foo.txt", None),
            ("foo.txt.twig", None),
            ("foo.css", Some("css")),
            ("foo.css.twig", Some("css")),
            ("foo.js", Some("js")),
            ("foo.js.twig", Some("js")),
            ("foo.json", Some("js")),
            ("foo.json.twig", Some("js")),
            ("foo.xml", Some("html")),
            ("foo.xml.twig", Some("html")),
            ("foo.twig", Some("html")),
            ("foo.", Some("html")),
            ("a.b/c", Some("html")),
            ("a.js/c", Some("html")),
            ("dir/", Some("html")),
            ("dir\\", Some("html")),
            (".js", Some("js")),
        ];
        for (name, want) in cases {
            assert_eq!(guess_strategy(name).as_deref(), *want, "{name}");
        }
    }
}
