//! Port of `SourceTest.php`.

use super::Source;

#[test]
fn get_column() {
    let source = Source::new("foo\nbarbaz\nqux", "index");
    assert_eq!(source.column(0), 1);
    assert_eq!(source.column(2), 3);
    assert_eq!(source.column(4), 1);
    assert_eq!(source.column(7), 4);
    assert_eq!(Source::new("foo\r\nbar", "index").column(5), 1);
    assert_eq!(Source::new("foo\rbar", "index").column(4), 1);
    assert_eq!(source.column_at(None), None);
    assert_eq!(source.column_at(Some(2)), Some(3));
}

#[test]
fn column_edge_cases() {
    let crlf = Source::new("ab\r\ncd", "i");
    // offset pointing at the "\n" of "\r\n": PHP normalises the prefix to "ab\n" -> column 1
    assert_eq!(crlf.column(3), 1);
    assert_eq!(crlf.column(2), 3);
    assert_eq!(crlf.column(4), 1);
    assert_eq!(crlf.column(100), 3);
    assert_eq!(Source::new("", "i").column(0), 1);
}

#[test]
fn accessors_and_equality() {
    let a = Source::with_path("code", "name", "/p");
    assert_eq!((a.code(), a.name(), a.path()), ("code", "name", "/p"));
    assert_eq!(a, a.clone());
    assert_ne!(a, Source::new("code", "name"));
    assert!(format!("{a:?}").contains("name"));
}
