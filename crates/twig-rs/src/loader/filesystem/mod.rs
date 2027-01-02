//! `Twig\Loader\FilesystemLoader`: templates from directories, grouped in namespaces.
//!
//! Names are `index.html` (main namespace) or `@admin/index.html`, normalised with the 3.31
//! rules (see [`names`]). Not supported: `phar://` archives; other URL schemes are treated as
//! absolute paths.

mod find;
mod names;
#[cfg(test)]
mod tests;

pub use names::MAIN_NAMESPACE;

use super::Loader;
use crate::error::Error;
use crate::source::Source;
use std::collections::HashMap;
use std::path::Path;

/// The path as the `&str` the loader stores (non-UTF-8 parts are replaced).
fn path_str(path: &(impl AsRef<Path> + ?Sized)) -> String {
    path.as_ref().to_string_lossy().into_owned()
}

/// `(mtime in nanoseconds, size)` of `path`: what `is_fresh` compares.
fn stamp(path: &str) -> Option<(u128, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    let nanos = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((nanos, meta.len()))
}
use std::sync::Mutex;

#[derive(Default)]
struct State {
    /// Namespace to directories, in insertion order of the namespaces.
    paths: Vec<(String, Vec<String>)>,
    cache: HashMap<String, String>,
    error_cache: HashMap<String, String>,
    /// Per template name: the file it was last read from and that file's
    /// `(mtime in nanoseconds, size)` at the time (`is_fresh`).
    stamps: HashMap<String, (String, (u128, u64))>,
    /// Lookups neither read nor fill `cache` and `error_cache` (`set_lookup_cache(false)`).
    uncached: bool,
}

impl State {
    fn dirs(&self, ns: &str) -> Option<&Vec<String>> {
        self.paths.iter().find(|(n, _)| n == ns).map(|(_, d)| d)
    }

    /// Empties `ns`, creating it when it is new.
    fn reset(&mut self, ns: &str) {
        match self.paths.iter_mut().find(|(n, _)| n == ns) {
            Some((_, dirs)) => dirs.clear(),
            None => self.paths.push((ns.to_owned(), Vec::new())),
        }
    }

    fn push(&mut self, ns: &str, path: String, append: bool) {
        if !self.paths.iter().any(|(n, _)| n == ns) {
            self.paths.push((ns.to_owned(), Vec::new()));
        }
        if let Some((_, dirs)) = self.paths.iter_mut().find(|(n, _)| n == ns) {
            if append {
                dirs.push(path);
            } else {
                dirs.insert(0, path);
            }
        }
    }

    fn invalidate(&mut self) {
        self.cache.clear();
        self.error_cache.clear();
    }
}

/// Loads templates from the filesystem.
pub struct FilesystemLoader {
    root: String,
    state: Mutex<State>,
}

impl FilesystemLoader {
    /// A loader for `paths` in the main namespace (`root` defaults to the current directory;
    /// an existing `root` is canonicalised). Fails when a path is not a directory.
    pub fn new<P: AsRef<Path>>(
        paths: impl IntoIterator<Item = P>,
        root: Option<&str>,
    ) -> Result<Self, Error> {
        let loader = Self::empty(root);
        let paths: Vec<P> = paths.into_iter().collect();
        if !paths.is_empty() {
            loader.set_paths(paths, MAIN_NAMESPACE)?;
        }
        Ok(loader)
    }

    /// A loader for one directory in the main namespace: `FilesystemLoader::from_dir("templates")?`.
    pub fn from_dir(dir: impl AsRef<Path>) -> Result<Self, Error> {
        Self::new([dir], None)
    }

    /// A loader without paths whose relative directories resolve against `root`.
    pub fn rooted(root: impl AsRef<Path>) -> Self {
        Self::empty(Some(&path_str(root.as_ref())))
    }

    /// A loader without paths.
    pub fn empty(root: Option<&str>) -> Self {
        let base = match root {
            Some(r) => std::fs::canonicalize(r)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| r.to_owned()),
            None => std::env::current_dir()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
        Self {
            root: format!("{base}{}", std::path::MAIN_SEPARATOR),
            state: Mutex::new(State::default()),
        }
    }

    fn with_state<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let mut guard = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        f(&mut guard)
    }

    /// Forgets the found paths and the failed lookups, so every name is searched for again.
    ///
    /// These caches do not expire: without this call a template that was missing once stays
    /// missing, and one that was found keeps its path, while the loader lives. With
    /// `auto_reload` the environment calls it for you.
    pub fn clear_cache(&self) {
        self.with_state(State::invalidate);
    }

    /// Turns the lookup caches on (the default) or off. Off, every lookup searches the
    /// directories, so files that appear, vanish or move are seen at once, for one `stat` per
    /// directory searched.
    pub fn set_lookup_cache(&self, enabled: bool) {
        self.with_state(|s| {
            s.uncached = !enabled;
            s.invalidate();
        });
    }

    /// Whether lookups are cached (see [`set_lookup_cache`](Self::set_lookup_cache)).
    pub fn lookup_cache(&self) -> bool {
        self.with_state(|s| !s.uncached)
    }

    /// The directories of `namespace`, in lookup order.
    pub fn paths(&self, namespace: &str) -> Vec<String> {
        self.with_state(|s| s.dirs(namespace).cloned().unwrap_or_default())
    }

    /// The namespaces that have paths, in the order they were first used.
    pub fn namespaces(&self) -> Vec<String> {
        self.with_state(|s| s.paths.iter().map(|(n, _)| n.clone()).collect())
    }

    /// Replaces the directories of `namespace`.
    pub fn set_paths<P: AsRef<Path>>(
        &self,
        paths: impl IntoIterator<Item = P>,
        namespace: &str,
    ) -> Result<(), Error> {
        self.with_state(|s| s.reset(namespace));
        for p in paths {
            self.add_path(p, namespace)?;
        }
        Ok(())
    }

    /// Appends a directory; it must exist.
    pub fn add_path(&self, path: impl AsRef<Path>, namespace: &str) -> Result<(), Error> {
        self.insert_path(path, namespace, true, true)
    }

    /// Appends a directory without checking that it exists.
    pub fn add_path_unchecked(&self, path: impl AsRef<Path>, namespace: &str) {
        let _ = self.insert_path(path, namespace, true, false);
    }

    /// Prepends a directory; it must exist.
    pub fn prepend_path(&self, path: impl AsRef<Path>, namespace: &str) -> Result<(), Error> {
        self.insert_path(path, namespace, false, true)
    }

    /// Prepends a directory without checking that it exists.
    pub fn prepend_path_unchecked(&self, path: impl AsRef<Path>, namespace: &str) {
        let _ = self.insert_path(path, namespace, false, false);
    }

    fn insert_path(
        &self,
        path: impl AsRef<Path>,
        namespace: &str,
        append: bool,
        check: bool,
    ) -> Result<(), Error> {
        let path = path_str(path.as_ref());
        let path = path.as_str();
        self.with_state(State::invalidate);
        if check {
            let full = if names::is_absolute(path) {
                path.to_owned()
            } else {
                format!("{}{path}", self.root)
            };
            if !Path::new(&full).is_dir() {
                return Err(Error::loader(format!(
                    "The \"{path}\" directory does not exist (\"{full}\")."
                )));
            }
        }
        let path = path.trim_end_matches(['/', '\\']).to_owned();
        self.with_state(|s| s.push(namespace, path, append));
        Ok(())
    }

    fn template_path(&self, name: &str) -> Result<String, Error> {
        self.find_template(name, true)?
            .ok_or_else(|| Error::loader(format!("Unable to find template \"{name}\".")))
    }

    fn read(path: &str, name: &str) -> Result<String, Error> {
        let bytes = std::fs::read(path).map_err(|e| {
            Error::loader(format!("Unable to read template \"{name}\" ({path}): {e}."))
        })?;
        String::from_utf8(bytes).map_err(|_| {
            Error::loader(format!(
                "Template \"{name}\" ({path}) is not valid UTF-8; use a BytesLoader for other charsets."
            ))
        })
    }
}

impl Loader for FilesystemLoader {
    fn source(&self, name: &str) -> Result<Source, Error> {
        let path = self.template_path(name)?;
        // stat before reading: a change in between only causes a spurious reload
        let stamp = stamp(&path);
        let code = Self::read(&path, name)?;
        let name = names::normalize(name);
        if let Some(stamp) = stamp {
            self.with_state(|s| s.stamps.insert(name.clone(), (path.clone(), stamp)));
        }
        Ok(Source::with_path(code, name, path))
    }

    fn exists(&self, name: &str) -> bool {
        let name = names::normalize(name);
        if self.with_state(|s| s.cache.contains_key(&name)) {
            return true;
        }
        matches!(self.find_template(&name, false), Ok(Some(_)))
    }

    fn cache_key(&self, name: &str) -> Result<String, Error> {
        let path = self.template_path(name)?;
        Ok(path
            .strip_prefix(self.root.as_str())
            .map_or(path.clone(), str::to_owned))
    }

    /// One `stat`: the template is fresh when the name still resolves to the file it was read
    /// from and that file's modification time and size are those seen then; for a name never
    /// read through this loader, when its file was not modified before `time`.
    fn is_fresh(&self, name: &str, time: i64) -> Result<bool, Error> {
        let path = self.template_path(name)?;
        let Some(current) = stamp(&path) else {
            return Ok(false);
        };
        let name = names::normalize(name);
        let unchanged = self.with_state(|s| {
            s.stamps
                .get(&name)
                .map(|(seen_path, seen)| *seen_path == path && *seen == current)
        });
        Ok(unchanged.unwrap_or_else(|| {
            i64::try_from(current.0 / 1_000_000_000).is_ok_and(|secs| secs < time)
        }))
    }

    fn clear_cache(&self) {
        FilesystemLoader::clear_cache(self);
    }

    fn class_name(&self) -> String {
        "Twig\\Loader\\FilesystemLoader".to_owned()
    }
}
