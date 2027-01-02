//! Port of `Loader/FilesystemTest.php` over a temporary directory tree.

use super::*;
use std::fs;
use std::path::PathBuf;

/// A throw-away directory tree that mirrors `tests/Loader/Fixtures`.
struct Tree(PathBuf);

impl Tree {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("twig-rs-fs-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let files = [
            ("normal/index.html", "path\n"),
            ("normal_bis/index.html", "path (bis)\n"),
            ("normal_ter/index.html", "path (ter)\n"),
            ("normal_final/index.html", "path (final)\n"),
            ("named/index.html", "named path\n"),
            ("named_bis/index.html", "named path (bis)\n"),
            ("named_ter/index.html", "named path (ter)\n"),
            ("named_final/index.html", "named path (final)\n"),
            ("named_quater/named_absolute.html", "named path (quater)\n"),
            ("errors/index.html", "errors index\n"),
            (
                "themes/theme1/blocks.html.twig",
                "{% block b1 %}block from theme 1{% endblock %}{% block b2 %}b2 from 1{% endblock %}",
            ),
            (
                "themes/theme2/blocks.html.twig",
                "{% extends \"@default_theme/blocks.html.twig\" %}{% block b2 %}block from theme 2{% endblock %}",
            ),
            ("bad/binary.html", "\u{0}"),
        ];
        for (name, code) in files {
            let path = dir.join(name);
            let _ = fs::create_dir_all(path.parent().unwrap_or(&dir));
            let _ = fs::write(path, code);
        }
        let _ = fs::write(dir.join("bad/latin1.html"), [0xE9_u8]);
        Tree(dir)
    }

    fn p(&self, rel: &str) -> String {
        format!("{}/{rel}", self.0.to_string_lossy())
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn code(l: &FilesystemLoader, name: &str) -> String {
    l.source(name)
        .map(|s| s.code().to_owned())
        .unwrap_or_default()
}

fn err(r: Result<impl std::fmt::Debug, Error>) -> String {
    r.err().map(|e| e.to_string()).unwrap_or_default()
}

#[test]
fn source_has_name_and_path() {
    let t = Tree::new("source");
    let l = FilesystemLoader::new([t.p("")], None).expect("dir");
    let s = l.source("errors/index.html").expect("found");
    assert_eq!(s.name(), "errors/index.html");
    assert!(s.path().ends_with("errors/index.html"));
    assert_eq!(s.code(), "errors index\n");
}

#[test]
fn source_name_is_normalized() {
    let t = Tree::new("norm");
    let l = FilesystemLoader::new([t.p("")], None).expect("dir");
    l.add_path(t.p(""), "foo").expect("dir");
    for (expected, name) in [
        ("errors/index.html", "errors\\index.html"),
        ("errors/index.html", "/errors/index.html"),
        ("errors/index.html", "./errors/index.html"),
        ("errors/index.html", "filters/../errors/index.html"),
        ("errors/index.html", "@__main__/errors/index.html"),
        ("@foo/errors/index.html", "@foo//errors/index.html"),
        (
            "@foo/errors/index.html",
            "@foo/filters/../errors/index.html",
        ),
    ] {
        assert_eq!(
            l.source(name).map(|s| s.name().to_owned()).ok().as_deref(),
            Some(expected),
            "{name}"
        );
    }
}

#[test]
fn normalizing_keeps_the_namespace() {
    let t = Tree::new("ns");
    let l = FilesystemLoader::new([t.p("normal")], None).expect("dir");
    l.add_path(t.p("named"), "named").expect("dir");
    assert!(l.exists("@named/index.html"));
    assert!(!l.exists("/@named/index.html"));
    assert!(!l.exists("./@named/index.html"));
    assert!(!l.exists("@__main__/@named/index.html"));
}

#[test]
fn error_messages_use_the_name_as_passed() {
    let t = Tree::new("errmsg");
    let l = FilesystemLoader::new([t.p("")], None).expect("dir");
    for (expected, name) in [
        (
            "Unable to find template \"errors\\missing.html\"",
            "errors\\missing.html",
        ),
        (
            "Unable to find template \"/errors/missing.html\"",
            "/errors/missing.html",
        ),
        (
            "Unable to find template \"./errors/missing.html\"",
            "./errors/missing.html",
        ),
        (
            "Unable to find template \"@__main__/errors/missing.html\"",
            "@__main__/errors/missing.html",
        ),
        (
            "outside configured directories (errors/../../../etc/passwd)",
            "errors/../../../etc/passwd",
        ),
    ] {
        assert!(err(l.source(name)).contains(expected), "{name}");
    }
    // a second spelling does not reuse the first spelling's message
    assert!(
        err(l.source("errors/missing.html"))
            .contains("Unable to find template \"errors/missing.html\"")
    );
    // the cached failure is reported again, without a lookup
    assert!(err(l.source("errors/missing.html")).contains("Unable to find template"));
    assert!(!l.exists("errors/missing.html"));
}

#[test]
fn security() {
    let t = Tree::new("sec");
    let l = FilesystemLoader::new([t.p("")], None).expect("dir");
    l.add_path(t.p(""), "foo").expect("dir");
    for name in [
        "AutoloaderTest\0.php",
        "..\\AutoloaderTest.php",
        "..\\\\\\AutoloaderTest.php",
        "../AutoloaderTest.php",
        "..////AutoloaderTest.php",
        "./../AutoloaderTest.php",
        ".\\..\\AutoloaderTest.php",
        "././././././../AutoloaderTest.php",
        ".\\./.\\./.\\./../AutoloaderTest.php",
        "foo/../../AutoloaderTest.php",
        "foo\\..\\..\\AutoloaderTest.php",
        "foo/../bar/../../AutoloaderTest.php",
        "foo/bar/../../../AutoloaderTest.php",
        "filters/../../AutoloaderTest.php",
        "filters//..//..//AutoloaderTest.php",
        "filters\\..\\..\\AutoloaderTest.php",
        "filters\\\\..\\\\..\\\\AutoloaderTest.php",
        "filters\\//../\\/\\..\\AutoloaderTest.php",
        "/../AutoloaderTest.php",
        "@__main__/../AutoloaderTest.php",
        "@foo/../AutoloaderTest.php",
        "@__main__/../../AutoloaderTest.php",
        "@foo/../../AutoloaderTest.php",
    ] {
        let message = err(l.cache_key(name));
        assert!(!message.is_empty(), "{name:?} must fail");
        assert!(
            !message.contains("Unable to find template"),
            "{name:?}: {message}"
        );
    }
}

#[test]
fn paths_and_prepending() {
    let t = Tree::new("paths");
    let base = t.p("");
    let base = base.trim_end_matches('/');
    let l = FilesystemLoader::new(
        [format!("{base}/normal"), format!("{base}/normal_bis")],
        None,
    )
    .expect("dirs");
    l.set_paths(
        [format!("{base}/named"), format!("{base}/named_bis")],
        "named",
    )
    .expect("dirs");
    l.add_path(format!("{base}/named_ter"), "named")
        .expect("dir");
    l.add_path(format!("{base}/normal_ter"), MAIN_NAMESPACE)
        .expect("dir");
    l.prepend_path(format!("{base}/normal_final"), MAIN_NAMESPACE)
        .expect("dir");
    l.prepend_path(format!("{base}/named/../named_quater"), "named")
        .expect("dir");
    l.prepend_path(format!("{base}/named_final"), "named")
        .expect("dir");
    assert_eq!(
        l.paths(MAIN_NAMESPACE),
        [
            format!("{base}/normal_final"),
            format!("{base}/normal"),
            format!("{base}/normal_bis"),
            format!("{base}/normal_ter"),
        ]
    );
    assert_eq!(
        l.paths("named"),
        [
            format!("{base}/named_final"),
            format!("{base}/named/../named_quater"),
            format!("{base}/named"),
            format!("{base}/named_bis"),
            format!("{base}/named_ter"),
        ]
    );
    assert!(
        l.cache_key("@named/named_absolute.html")
            .expect("found")
            .ends_with("named_quater/named_absolute.html")
    );
    assert_eq!(code(&l, "index.html"), "path (final)\n");
    assert_eq!(code(&l, "@__main__/index.html"), "path (final)\n");
    assert_eq!(code(&l, "@named/index.html"), "named path (final)\n");
    assert_eq!(l.namespaces(), [MAIN_NAMESPACE, "named"]);
}

#[test]
fn relative_paths_use_the_root() {
    let t = Tree::new("root");
    let l = FilesystemLoader::new(["normal", "normal_bis"], Some(&t.p(""))).expect("relative dirs");
    assert_eq!(code(&l, "index.html"), "path\n");
    let key = l.cache_key("index.html").expect("found");
    assert_eq!(key, "normal/index.html");
    // `..` segments in a configured directory are resolved by the OS
    l.add_path("named/../normal_ter", "x").expect("dir");
    assert_eq!(code(&l, "@x/index.html"), "path (ter)\n");
}

#[test]
fn constructor_and_namespaces() {
    let l = FilesystemLoader::new(Vec::<String>::new(), None).expect("empty");
    assert!(l.paths(MAIN_NAMESPACE).is_empty() && l.namespaces().is_empty());
    let tmp = std::env::temp_dir().to_string_lossy().into_owned();
    let l = FilesystemLoader::new([tmp.clone()], None).expect("tmp");
    assert_eq!(l.namespaces(), [MAIN_NAMESPACE]);
    l.add_path(&tmp, "named").expect("tmp");
    assert_eq!(l.namespaces(), [MAIN_NAMESPACE, "named"]);
}

#[test]
fn a_path_that_is_not_a_directory_is_rejected() {
    let t = Tree::new("notdir");
    let root = t.p("");
    {
        for prepend in [false, true] {
            for rel in ["missing", "normal/index.html"] {
                let l = FilesystemLoader::empty(Some(&root));
                let r = if prepend {
                    l.prepend_path(rel, "named")
                } else {
                    l.add_path(rel, "named")
                };
                let canonical = fs::canonicalize(&root)
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                assert_eq!(
                    err(r),
                    format!("The \"{rel}\" directory does not exist (\"{canonical}/{rel}\").")
                );
                assert!(l.paths("named").is_empty());
            }
        }
    }
}

#[test]
fn unchecked_paths_accept_missing_directories() {
    let t = Tree::new("unchecked");
    for prepend in [false, true] {
        let l = FilesystemLoader::empty(Some(&t.p("")));
        l.add_path_unchecked("named", "named");
        if prepend {
            l.prepend_path_unchecked("missing/", "named");
        } else {
            l.add_path_unchecked("missing/", "named");
        }
        let expected = if prepend {
            ["missing", "named"]
        } else {
            ["named", "missing"]
        };
        assert_eq!(l.paths("named"), expected);
        assert_eq!(code(&l, "@named/index.html"), "named path\n");
        assert_eq!(
            err(l.source("@named/nowhere.html")),
            format!(
                "Unable to find template \"@named/nowhere.html\" (looked into: {}).",
                expected.join(", ")
            )
        );
    }
}

#[test]
fn adding_a_path_invalidates_the_caches() {
    let t = Tree::new("invalidate");
    for prepend in [false, true] {
        let l = FilesystemLoader::empty(Some(&t.p("")));
        l.add_path("normal", "named").expect("dir");
        assert!(!l.exists("@named/named_absolute.html"));
        if prepend {
            l.prepend_path_unchecked("named_quater", "named");
        } else {
            l.add_path_unchecked("named_quater", "named");
        }
        assert_eq!(
            code(&l, "@named/named_absolute.html"),
            "named path (quater)\n"
        );
    }
}

#[test]
fn namespaces_do_not_share_the_cache() {
    let t = Tree::new("cache");
    let l = FilesystemLoader::new([t.p("normal")], None).expect("dir");
    l.add_path(t.p("named"), "named").expect("dir");
    assert_eq!(code(&l, "@named/index.html"), "named path\n");
    assert_eq!(code(&l, "index.html"), "path\n");
    assert!(
        err(l.source("@named/nowhere.html"))
            .contains("Unable to find template \"@named/nowhere.html\"")
    );
    assert!(
        err(l.source("@nope/index.html"))
            .contains("There are no registered paths for namespace \"nope\".")
    );
    assert!(err(l.source("@broken")).contains("Malformed namespaced template name"));
}

#[test]
fn exists_always_returns_a_bool() {
    let t = Tree::new("exists");
    let l = FilesystemLoader::empty(None);
    for name in ["foo\0.twig", "../foo.twig", "@foo", "foo", "@foo/bar.twig"] {
        assert!(!l.exists(name), "{name:?}");
    }
    l.add_path(t.p("normal"), MAIN_NAMESPACE).expect("dir");
    assert!(l.exists("index.html") && l.exists("index.html"));
    l.add_path(t.p("normal"), "foo").expect("dir");
    assert!(l.exists("@foo/index.html"));
}

#[test]
fn cache_keys_freshness_and_class_name() {
    let t = Tree::new("fresh");
    let l = FilesystemLoader::new([t.p("normal")], None).expect("dir");
    assert!(
        l.cache_key("index.html")
            .expect("key")
            .ends_with("normal/index.html")
    );
    assert_eq!(l.is_fresh("index.html", i64::MAX).ok(), Some(true));
    assert_eq!(l.is_fresh("index.html", 0).ok(), Some(false));
    assert!(l.is_fresh("none.html", 0).is_err());
    assert_eq!(l.class_name(), "Twig\\Loader\\FilesystemLoader");
}

#[test]
fn unreadable_and_non_utf8_templates_fail() {
    let t = Tree::new("bad");
    let l = FilesystemLoader::new([t.p("bad")], None).expect("dir");
    assert!(err(l.source("latin1.html")).contains("not valid UTF-8"));
    let missing = FilesystemLoader::read("/definitely/not/here.twig", "x");
    assert!(err(missing).contains("Unable to read template \"x\""));
}

#[test]
fn environment_renders_blocks_through_namespaces() {
    use crate::{Array, Environment};
    let t = Tree::new("env");
    let l = FilesystemLoader::empty(None);
    l.add_path(t.p("themes/theme2"), MAIN_NAMESPACE)
        .expect("dir");
    l.add_path(t.p("themes/theme1"), MAIN_NAMESPACE)
        .expect("dir");
    l.add_path(t.p("themes/theme1"), "default_theme")
        .expect("dir");
    let mut env = Environment::new();
    env.set_loader(l);
    let tpl = env.load("blocks.html.twig").expect("loads");
    assert_eq!(
        tpl.render_block("b2", &Array::new()).ok().as_deref(),
        Some("block from theme 2")
    );
}

#[test]
fn lookups_stay_cached_until_the_cache_is_cleared() {
    let t = Tree::new("clear");
    let l = FilesystemLoader::new([t.p("normal")], None).expect("dir");
    let late = format!("{}/late.html", t.p("normal"));

    // A miss is remembered: creating the file does not make it appear.
    assert!(!l.exists("late.html") && l.source("late.html").is_err());
    fs::write(&late, "late\n").expect("write");
    assert!(!l.exists("late.html") && l.source("late.html").is_err());
    l.clear_cache();
    assert!(l.exists("late.html"));
    assert_eq!(code(&l, "late.html"), "late\n");

    // A hit is remembered as well: the deleted file still "exists" until the cache is cleared.
    fs::remove_file(&late).expect("remove");
    assert!(l.exists("late.html"));
    l.clear_cache();
    assert!(!l.exists("late.html"));
    assert!(err(l.source("late.html")).contains("Unable to find template \"late.html\""));
}

#[test]
fn without_the_lookup_cache_changes_are_seen_at_once() {
    let t = Tree::new("uncached");
    let l = FilesystemLoader::new([t.p("normal_bis"), t.p("normal")], None).expect("dir");
    assert!(l.lookup_cache());
    assert!(!l.exists("late.html"));
    l.set_lookup_cache(false);
    assert!(!l.lookup_cache());

    let late = format!("{}/late.html", t.p("normal"));
    fs::write(&late, "late\n").expect("write");
    assert_eq!(code(&l, "late.html"), "late\n");
    // A file in a directory that is searched earlier takes over.
    fs::write(format!("{}/late.html", t.p("normal_bis")), "earlier\n").expect("write");
    assert_eq!(code(&l, "late.html"), "earlier\n");
    fs::remove_file(format!("{}/late.html", t.p("normal_bis"))).expect("remove");
    fs::remove_file(&late).expect("remove");
    assert!(!l.exists("late.html") && l.source("late.html").is_err());
    l.with_state(|s| assert!(s.cache.is_empty() && s.error_cache.is_empty()));

    // Back on, lookups are remembered again.
    l.set_lookup_cache(true);
    assert!(!l.exists("late.html"));
    fs::write(&late, "late\n").expect("write");
    assert!(!l.exists("late.html"));
}
