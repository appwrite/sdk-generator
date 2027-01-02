use crate::env::{CacheLimit, Environment, EnvironmentOptions};
use crate::loader::{ArrayLoader, Loader};
use crate::{Array, Error, Source};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn body(i: usize) -> String {
    format!("<p>{i}</p>{{% for x in items %}}<li>{{{{ x }}}} {i}</li>{{% endfor %}}")
}

fn limited(limit: Option<CacheLimit>, n: usize) -> Environment {
    let mut env = Environment::with_options(EnvironmentOptions {
        template_cache_limit: limit,
        ..EnvironmentOptions::default()
    });
    let templates: Vec<(String, String)> = (0..n).map(|i| (format!("t{i}"), body(i))).collect();
    env.set_loader(ArrayLoader::with_templates(templates));
    env
}

fn unit_cost() -> usize {
    let env = limited(Some(CacheLimit::mib(1)), 1);
    env.load("t0").unwrap();
    env.cache_stats().approx_bytes
}

#[test]
fn stats_count_hits_misses_and_bytes() {
    let env = limited(Some(CacheLimit::mib(1)), 2);
    env.load("t0").unwrap();
    env.load("t0").unwrap();
    env.load("t1").unwrap();
    let s = env.cache_stats();
    assert_eq!((s.entries, s.hits, s.misses, s.evictions), (2, 1, 2, 0));
    assert!(s.approx_bytes > 0);
}

#[test]
fn unlimited_cache_reports_entries_and_bytes_only() {
    let env = limited(None, 3);
    for i in 0..3 {
        env.load(&format!("t{i}")).unwrap();
    }
    let s = env.cache_stats();
    assert_eq!(s.entries, 3);
    assert!(s.approx_bytes > 0);
    assert_eq!((s.hits, s.misses, s.evictions), (0, 0, 0));
}

#[test]
fn eviction_keeps_the_budget() {
    let unit = unit_cost();
    let budget = unit * 3 + unit / 2;
    let env = limited(Some(CacheLimit::bytes(budget)), 12);
    for i in 0..12 {
        env.load(&format!("t{i}")).unwrap();
        assert!(env.cache_stats().approx_bytes <= budget);
    }
    let s = env.cache_stats();
    assert_eq!(s.entries, 3);
    assert_eq!(s.evictions, 9);
}

#[test]
fn second_chance_keeps_hot_entries() {
    let unit = unit_cost();
    let env = limited(Some(CacheLimit::bytes(unit * 3 + unit / 2)), 8);
    env.load("t0").unwrap();
    for i in 1..8 {
        env.load("t0").unwrap(); // keeps t0 referenced
        env.load(&format!("t{i}")).unwrap();
    }
    let before = env.cache_stats().misses;
    env.load("t0").unwrap();
    assert_eq!(env.cache_stats().misses, before, "t0 survived the churn");
}

#[test]
fn oversize_entries_are_returned_but_not_cached() {
    let env = limited(Some(CacheLimit::bytes(64)), 1);
    let out = env.render("t0", ctx()).unwrap();
    assert!(out.contains("<li>a 0</li>"));
    let s = env.cache_stats();
    assert_eq!((s.entries, s.approx_bytes, s.misses), (0, 0, 1));
}

#[test]
fn failures_are_not_cached() {
    let env = limited(Some(CacheLimit::mib(1)), 1);
    assert!(env.load("missing").is_err());
    assert!(env.load("missing").is_err());
    let s = env.cache_stats();
    assert_eq!((s.entries, s.misses), (0, 2));
}

#[test]
fn clear_resets_entries_and_bytes() {
    let env = limited(Some(CacheLimit::mib(1)), 2);
    env.load("t0").unwrap();
    assert!(env.has_loaded_templates());
    env.clear_cache();
    let s = env.cache_stats();
    assert_eq!((s.entries, s.approx_bytes), (0, 0));
    assert!(!env.has_loaded_templates());
}

struct Counting(AtomicUsize);

impl Loader for Counting {
    fn source(&self, name: &str) -> Result<Source, Error> {
        self.0.fetch_add(1, SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(30));
        Ok(Source::new("hello", name))
    }
    fn exists(&self, _: &str) -> bool {
        true
    }
}

#[test]
fn concurrent_first_loads_compile_once() {
    let counting = Arc::new(Counting(AtomicUsize::new(0)));
    let mut env = Environment::with_options(EnvironmentOptions {
        template_cache_limit: Some(CacheLimit::mib(1)),
        ..EnvironmentOptions::default()
    });
    env.set_loader(counting.clone());
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| env.load("same").unwrap());
        }
    });
    assert_eq!(counting.0.load(SeqCst), 1);
    assert_eq!(env.cache_stats().misses, 1);
}

fn ctx() -> Array {
    let mut a = Array::new();
    let items: Array = ["a", "b"].into_iter().map(crate::Value::from).collect();
    a.insert_str("items", crate::Value::from(items));
    a
}

#[test]
fn eight_threads_with_a_tiny_budget_match_unlimited() {
    let unit = unit_cost();
    let small = limited(Some(CacheLimit::bytes(unit * 2)), 20);
    let big = limited(None, 20);
    let c = ctx();
    std::thread::scope(|s| {
        for t in 0..8 {
            let (small, big, c) = (&small, &big, &c);
            s.spawn(move || {
                for round in 0..200 {
                    let name = format!("t{}", (round * 7 + t) % 20);
                    assert_eq!(
                        small.render(&name, c).unwrap(),
                        big.render(&name, c).unwrap()
                    );
                }
            });
        }
    });
    let s = small.cache_stats();
    assert!(s.evictions > 0);
    assert!(s.approx_bytes <= unit * 2);
}

#[test]
fn string_template_flood_stays_under_budget() {
    let budget = 2 * 1024 * 1024;
    let env = limited(Some(CacheLimit::bytes(budget)), 0);
    let c = ctx();
    for i in 0..20_000 {
        let out = env.create_template(&body(i)).unwrap().render(&c).unwrap();
        assert!(out.starts_with(&format!("<p>{i}</p>")));
    }
    let s = env.cache_stats();
    assert!(s.approx_bytes <= budget, "{s:?}");
    assert!(s.evictions > 19_000, "{s:?}");
}

#[test]
fn eviction_during_and_between_renders_is_safe() {
    let mut env = Environment::with_options(EnvironmentOptions {
        template_cache_limit: Some(CacheLimit::bytes(1)),
        ..EnvironmentOptions::default()
    });
    let templates = [
        ("parent", "[{% block b %}parent{% endblock %}]"),
        ("other", "other"),
        (
            "child",
            "{% extends 'parent' %}{% block b %}{% include 'other' %}-{{ parent() }}{% endblock %}",
        ),
        (
            "embed",
            "{% embed 'parent' %}{% block b %}{% include 'other' %}{% endblock %}{% endembed %}",
        ),
    ];
    env.set_loader(ArrayLoader::with_templates(templates));
    // A budget of one byte caches nothing: every nested load is "evicted" at once, while the
    // render still holds its own references.
    let c = Array::new();
    assert_eq!(env.render("child", &c).unwrap(), "[other-parent]");
    assert_eq!(env.render("embed", &c).unwrap(), "[other]");
    // Same with a budget that holds roughly one template: parent is evicted by `other`/`child`.
    let unit = {
        let e = limited(Some(CacheLimit::mib(1)), 1);
        e.load("t0").unwrap();
        e.cache_stats().approx_bytes
    };
    env = Environment::with_options(EnvironmentOptions {
        template_cache_limit: Some(CacheLimit::bytes(unit + unit / 2)),
        ..EnvironmentOptions::default()
    });
    env.set_loader(ArrayLoader::with_templates(templates));
    for _ in 0..3 {
        assert_eq!(env.render("child", &c).unwrap(), "[other-parent]");
        assert_eq!(env.render("embed", &c).unwrap(), "[other]");
    }
    assert!(env.cache_stats().evictions > 0);
}
