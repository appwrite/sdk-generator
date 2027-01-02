//! Compares the built-in slugger with the answers of Symfony's `AsciiSlugger` and of ICU's
//! transliterators, recorded in `tests/data/slug/*.tsv` by `gen/slug/cases.mjs`.
//!
//! `SLUG_ORACLE_DIR` names a directory with more such files, for a wider sweep.

use super::slug::slugify;
use super::translit;

/// A field as PHP's `json_encode` wrote it, without the quotes.
fn unescape(field: &str) -> String {
    let mut result = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            result.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => result.push('\n'),
            Some('t') => result.push('\t'),
            Some('r') => result.push('\r'),
            Some('b') => result.push('\u{8}'),
            Some('f') => result.push('\u{c}'),
            Some('u') => {
                let code: String = chars.by_ref().take(4).collect();
                let code = u32::from_str_radix(&code, 16).unwrap_or(0xFFFD);
                result.push(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER));
            }
            Some(other) => result.push(other),
            None => {}
        }
    }
    result
}

fn transliterate(id: &str, text: &str) -> String {
    let data = translit::data();
    let mut buffer = translit::Text::new(text.chars().collect());
    if id == "Any-Latin" {
        translit::any_latin(data, &mut buffer);
    } else if let Some(transform) = data.transform(id) {
        let limit = buffer.len();
        translit::transliterate(data, transform, &mut buffer, 0, limit);
    } else {
        return format!("no transliterator {id}");
    }
    buffer.into_chars().into_iter().collect()
}

/// Runs every row of `path` and returns the rows that differ, as text to print.
fn check(path: &std::path::Path) -> (usize, Vec<String>) {
    let content = std::fs::read_to_string(path).unwrap_or_default();
    let mut rows = 0;
    let mut failures = Vec::new();
    for line in content.lines().filter(|line| !line.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        let (actual, expected) = match fields.as_slice() {
            ["slug", locale, separator, text, expected] => {
                let locale = (!locale.is_empty()).then_some(*locale);
                (
                    slugify(&unescape(text), &unescape(separator), locale),
                    unescape(expected),
                )
            }
            ["icu", id, text, expected] => (transliterate(id, &unescape(text)), unescape(expected)),
            _ => (String::new(), format!("unreadable row: {line}")),
        };
        rows += 1;
        if actual != expected {
            failures.push(format!("{line}\n    got: {actual}"));
        }
    }
    (rows, failures)
}

#[test]
fn the_slugger_agrees_with_the_oracle() {
    let mut dirs = vec![std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/slug"
    ))];
    dirs.extend(std::env::var_os("SLUG_ORACLE_DIR").map(std::path::PathBuf::from));
    let mut total = 0;
    let mut failed = 0;
    for dir in dirs {
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "tsv"))
            .collect();
        files.sort();
        for file in files {
            let (rows, failures) = check(&file);
            println!(
                "{}: {} of {rows} rows differ",
                file.display(),
                failures.len()
            );
            let shown: usize = std::env::var("SLUG_ORACLE_SHOW")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(15);
            for failure in failures.iter().take(shown) {
                println!("  {failure}");
            }
            total += rows;
            failed += failures.len();
        }
    }
    assert!(total > 0, "no oracle rows found");
    assert_eq!(failed, 0, "{failed} of {total} oracle rows differ");
}

/// Text built to make ICU's rules take quadratic time: every rough breathing moves its `h`
/// in front of all the vowels before it, and every breathing after a capital looks back over
/// all the marks before it. The work budget ends both early; without it this test takes
/// hundreds of times as long.
#[test]
fn text_built_to_be_slow_stays_within_the_budget() {
    let size = 20_000;
    let vowels = "ἁ".repeat(size);
    let marks = format!("Α{}β", "\u{314}\u{301}".repeat(size / 2));
    // Run to the end, ICU's rules put every `h` in front of every `a`.
    let unbounded = format!("{}{}", "h".repeat(size), "a".repeat(size));
    let slug = slugify(&vowels, "-", None);
    assert!(slug.is_ascii() && slug.starts_with("hhhh"));
    assert_ne!(slug, unbounded, "the budget did not end the run");
    for (text, locale) in [(&vowels, Some("el")), (&marks, None), (&marks, Some("el"))] {
        assert!(slugify(text, "-", locale).is_ascii());
    }
    // The same shapes at an ordinary size are within the budget and come out as upstream.
    assert_eq!(
        slugify("ἁἁἁ ἅγιος Ἁ\u{301}β", "-", None),
        "hhhaaa-hagios-Hab"
    );
}

/// Each transliterator is decoded when a text first needs it, not with the tables.
#[test]
fn transliterators_are_decoded_on_demand() {
    let data = translit::Data::fresh();
    assert_eq!(data.decoded(), (0, 0));
    let mut latin = translit::Text::new("Crème".chars().collect());
    translit::any_latin(&data, &mut latin);
    assert_eq!(data.decoded().0, 0, "Latin text needs no transliterator");
    let mut russian = translit::Text::new("Привет".chars().collect());
    translit::any_latin(&data, &mut russian);
    assert_eq!(
        russian.into_chars().into_iter().collect::<String>(),
        "Privet"
    );
    assert_eq!(data.decoded().0, 1);
    assert!(data.transform("Russian-Latin/BGN").is_some());
    assert!(data.transform("Klingon-Latin").is_none());
    assert_eq!(data.decoded().0, 2);
}
