//! Template-name handling of `FilesystemLoader`: normalisation, namespace parsing and the
//! path-traversal guard (3.31 semantics).

use crate::error::Error;

/// Identifier of the main namespace.
pub const MAIN_NAMESPACE: &str = "__main__";

/// `FilesystemLoader::normalizeName()`: unifies separators, drops empty and `.` segments,
/// resolves `..` (never above the start) and strips a redundant `@__main__/` prefix. A name
/// that would then be mistaken for a namespaced one keeps the explicit prefix.
pub(super) fn normalize(name: &str) -> String {
    let name = name.replace('\\', "/");
    let needs_work = name.starts_with(['/', '.'])
        || name.contains("//")
        || name.contains("/.")
        || name.starts_with("@__main__/");
    if !needs_work {
        return name;
    }
    let (prefix, rest) = match name.strip_prefix('@').and_then(|_| name.find('/')) {
        Some(pos) => (&name[..=pos], &name[pos + 1..]),
        None => ("", name.as_str()),
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in rest.split('/') {
        if part == ".." && parts.last().is_some_and(|last| *last != "..") {
            parts.pop();
        } else if !part.is_empty() && part != "." {
            parts.push(part);
        }
    }
    let joined = parts.join("/");
    if prefix.is_empty() || prefix == "@__main__/" {
        // without the main namespace, a name starting with "@" would be read as namespaced
        return if joined.starts_with('@') {
            format!("@{MAIN_NAMESPACE}/{joined}")
        } else {
            joined
        };
    }
    format!("{prefix}{joined}")
}

/// `FilesystemLoader::parseName()`: `@namespace/template` or the main namespace.
pub(super) fn parse(name: &str) -> Result<(&str, &str), Error> {
    if let Some(rest) = name.strip_prefix('@') {
        let Some(pos) = rest.find('/') else {
            return Err(Error::loader(format!(
                "Malformed namespaced template name \"{name}\" (expecting \"@namespace/template_name\")."
            )));
        };
        return Ok((&rest[..pos], &rest[pos + 1..]));
    }
    Ok((MAIN_NAMESPACE, name))
}

/// `FilesystemLoader::validateName()`: rejects NUL bytes and names that climb out of the
/// configured directories.
pub(super) fn validate(name: &str, original: &str) -> Result<(), Error> {
    if name.contains('\0') {
        return Err(Error::loader("A template name cannot contain NUL bytes."));
    }
    let mut level = 0_i64;
    for part in name.trim_start_matches('/').split('/') {
        match part {
            ".." => level -= 1,
            "." => {}
            _ => level += 1,
        }
        if level < 0 {
            return Err(Error::loader(format!(
                "Looks like you try to load a template outside configured directories ({original})."
            )));
        }
    }
    Ok(())
}

/// `FilesystemLoader::isAbsolutePath()`: a leading slash or backslash, a Windows drive, or a
/// URL scheme (`phar://`, ...).
pub(super) fn is_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    if matches!(b.first(), Some(b'/' | b'\\')) {
        return true;
    }
    if b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'/' | b'\\') {
        return true;
    }
    path.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_names_like_upstream() {
        for (expected, name) in [
            ("errors/index.html", "errors\\index.html"),
            ("errors/index.html", "errors//index.html"),
            ("errors/index.html", "/errors/index.html"),
            ("errors/index.html", "./errors/index.html"),
            ("errors/index.html", "errors/./index.html"),
            ("errors/index.html", "filters/../errors/index.html"),
            ("errors/index.html", "filters/./..//errors/index.html"),
            ("errors/index.html", "@__main__/errors/index.html"),
            ("errors/index.html", "@__main__/./errors/index.html"),
            ("@foo/errors/index.html", "@foo/errors/index.html"),
            ("@foo/errors/index.html", "@foo//errors/index.html"),
            ("@foo/errors/index.html", "@foo/./errors/index.html"),
            (
                "@foo/errors/index.html",
                "@foo/filters/../errors/index.html",
            ),
            ("@__main__/@named/index.html", "/@named/index.html"),
            ("@__main__/@named/index.html", "@__main__/@named/index.html"),
            ("../x", "a/../../x"),
            ("plain/name.twig", "plain/name.twig"),
        ] {
            assert_eq!(normalize(name), expected, "{name}");
        }
    }

    #[test]
    fn parses_namespaces() {
        assert_eq!(parse("@a/b/c").ok(), Some(("a", "b/c")));
        assert_eq!(parse("a/b").ok(), Some((MAIN_NAMESPACE, "a/b")));
        let e = parse("@a").err().map(|e| e.to_string());
        assert_eq!(
            e.as_deref(),
            Some(
                "Malformed namespaced template name \"@a\" (expecting \"@namespace/template_name\")."
            )
        );
    }

    #[test]
    fn validates_traversal() {
        assert!(validate("a/b/../c", "a/b/../c").is_ok());
        assert!(validate("/a", "/a").is_ok());
        assert!(validate("a/./b", "x").is_ok());
        let e = validate("../x", "orig").err().map(|e| e.to_string());
        assert!(e.is_some_and(|m| m.contains("outside configured directories (orig)")));
        assert!(validate("a/../../x", "o").is_err());
        let nul = validate("a\0b", "o").err().map(|e| e.to_string());
        assert_eq!(
            nul.as_deref(),
            Some("A template name cannot contain NUL bytes.")
        );
    }

    #[test]
    fn absolute_paths() {
        for p in ["/a", "\\a", "C:/a", "c:\\a", "phar://x.phar", "vfs:/x"] {
            assert!(is_absolute(p), "{p}");
        }
        for p in ["a", "a/b", "C:a", "1x://a", "./a", ""] {
            assert!(!is_absolute(p), "{p}");
        }
    }
}
