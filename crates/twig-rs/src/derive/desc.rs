use crate::source::Source;
use std::time::UNIX_EPOCH;

/// Where the template of a `#[derive(Template)]` struct comes from. Built as a `static`, hence the
/// `const` constructors. [`reloading`](Self::reloading) reads `path` on every render (debug
/// builds) and falls back to the compiled-in copy when the file is gone.
#[derive(Debug)]
pub struct TemplateDesc {
    name: &'static str,
    key: &'static str,
    code: &'static str,
    path: Option<&'static str>,
}

impl TemplateDesc {
    /// Template `name` with compiled-in `code`. `key` identifies the struct in the template
    /// cache (unique per struct; the derive uses the file path or the module path and name).
    pub const fn embedded(name: &'static str, key: &'static str, code: &'static str) -> Self {
        TemplateDesc {
            name,
            key,
            code,
            path: None,
        }
    }

    /// Like [`embedded`](Self::embedded), but the file at `path` is read at run time and wins
    /// over `code` whenever it can be read.
    pub const fn reloading(
        name: &'static str,
        key: &'static str,
        code: &'static str,
        path: &'static str,
    ) -> Self {
        TemplateDesc {
            name,
            key,
            code,
            path: Some(path),
        }
    }

    /// The template name: what `include`/`extends` use when the template is registered in a
    /// [`TemplateSet`](super::TemplateSet), and what error messages show.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The template cache key (without the namespace prefix the environment adds).
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The file read at run time (debug builds), if any.
    pub fn path(&self) -> Option<&'static str> {
        self.path
    }

    /// Whether this description is read from disk at run time.
    pub fn is_reloading(&self) -> bool {
        self.path.is_some()
    }

    /// The current source: the file when it is readable, else the compiled-in text.
    pub fn source(&self) -> Source {
        if let Some(path) = self.path
            && let Ok(code) = std::fs::read_to_string(path)
        {
            return Source::with_path(code, self.name, path);
        }
        Source::from_static(self.code, self.name)
    }

    /// Whether a template compiled at `loaded_at` (epoch seconds) is still current. A file edited
    /// in or after that second counts as changed, so same-second edits are never missed.
    pub fn is_fresh(&self, loaded_at: i64) -> bool {
        let Some(path) = self.path else {
            return true;
        };
        let Ok(modified) = std::fs::metadata(path).and_then(|m| m.modified()) else {
            return true;
        };
        let secs = modified
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        secs < loaded_at
    }
}
