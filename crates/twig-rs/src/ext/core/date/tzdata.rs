//! Host-supplied and host-installed TZif timezone data.

use super::tzif::Tzif;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Returns the TZif data of a timezone, or `None` when the name is unknown.
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
pub type TzProvider = Box<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;
/// A timezone data provider for the thread default or one environment.
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub type TzProvider = Box<dyn Fn(&str) -> Option<Vec<u8>>>;
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
type ProviderFn = dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync;
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
type ProviderFn = dyn Fn(&str) -> Option<Vec<u8>>;

const CACHE_LIMIT: usize = 256;

#[derive(Default)]
struct TimezoneCache {
    positive: HashMap<String, Arc<Tzif>>,
    negative: HashSet<String>,
}

impl TimezoneCache {
    fn get(&self, key: &str) -> Option<Arc<Tzif>> {
        self.positive.get(key).cloned()
    }

    fn is_negative(&self, name: &str) -> bool {
        self.negative.contains(name)
    }

    fn insert_positive(&mut self, key: String, timezone: Arc<Tzif>) {
        if !self.positive.contains_key(&key) && self.len() >= CACHE_LIMIT {
            self.clear();
        }
        self.positive.insert(key, timezone);
    }

    fn insert_negative(&mut self, name: String) {
        if !self.negative.contains(&name) && self.len() >= CACHE_LIMIT {
            self.clear();
        }
        self.negative.insert(name);
    }

    fn len(&self) -> usize {
        self.positive.len() + self.negative.len()
    }

    fn clear(&mut self) {
        self.positive.clear();
        self.negative.clear();
    }
}

trait CacheStore {
    fn get(&self, key: &str) -> Option<Arc<Tzif>>;
    fn is_negative(&self, name: &str) -> bool;
    fn insert_positive(&self, key: String, timezone: Arc<Tzif>);
    fn insert_negative(&self, name: String);
}

impl CacheStore for RefCell<TimezoneCache> {
    fn get(&self, key: &str) -> Option<Arc<Tzif>> {
        self.borrow().get(key)
    }

    fn is_negative(&self, name: &str) -> bool {
        self.borrow().is_negative(name)
    }

    fn insert_positive(&self, key: String, timezone: Arc<Tzif>) {
        self.borrow_mut().insert_positive(key, timezone);
    }

    fn insert_negative(&self, name: String) {
        self.borrow_mut().insert_negative(name);
    }
}

impl CacheStore for std::sync::Mutex<TimezoneCache> {
    fn get(&self, key: &str) -> Option<Arc<Tzif>> {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(key)
    }

    fn is_negative(&self, name: &str) -> bool {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_negative(name)
    }

    fn insert_positive(&self, key: String, timezone: Arc<Tzif>) {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert_positive(key, timezone);
    }

    fn insert_negative(&self, name: String) {
        self.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert_negative(name);
    }
}

/// Provider and cache owned by one environment.
pub(crate) struct TimezoneDatabase {
    provider: TzProvider,
    cache: std::sync::Mutex<TimezoneCache>,
}

impl TimezoneDatabase {
    pub(crate) fn new(provider: TzProvider) -> Self {
        Self {
            provider,
            cache: std::sync::Mutex::new(TimezoneCache::default()),
        }
    }
}

thread_local! {
    static PROVIDER: RefCell<Option<TzProvider>> = const { RefCell::new(None) };
    static CACHE: RefCell<TimezoneCache> = RefCell::new(TimezoneCache::default());
    static ACTIVE_DATABASE: RefCell<Option<Arc<TimezoneDatabase>>> = const { RefCell::new(None) };
}

/// Restores the previous active timezone database when a render or validation scope ends.
pub(crate) struct ActiveTimezoneGuard {
    previous: Option<Arc<TimezoneDatabase>>,
}

impl ActiveTimezoneGuard {
    pub(crate) fn enter(database: Option<&Arc<TimezoneDatabase>>) -> Option<Self> {
        if database.is_none() && ACTIVE_DATABASE.with(|active| active.borrow().is_none()) {
            return None;
        }
        let next = database.cloned();
        let previous =
            ACTIVE_DATABASE.with(|active| std::mem::replace(&mut *active.borrow_mut(), next));
        Some(Self { previous })
    }
}

impl Drop for ActiveTimezoneGuard {
    fn drop(&mut self) {
        let previous = self.previous.take();
        ACTIVE_DATABASE.with(|active| *active.borrow_mut() = previous);
    }
}

#[cfg(all(test, unix))]
thread_local! {
    static SYSTEM_PROBES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Installs (or, with `None`, removes) this thread's default timezone data provider.
///
/// Environments with their own provider use it while rendering instead.
pub fn set_tz_provider(provider: Option<TzProvider>) {
    PROVIDER.with(|current| *current.borrow_mut() = provider);
    CACHE.with(|cache| cache.borrow_mut().clear());
}

pub(super) fn has_provider() -> bool {
    if ACTIVE_DATABASE.with(|active| active.borrow().is_some()) {
        return true;
    }
    PROVIDER.with(|provider| provider.borrow().is_some())
}

pub(super) fn has_system_tzdb() -> bool {
    #[cfg(unix)]
    {
        std::path::Path::new("/usr/share/zoneinfo").is_dir()
    }
    #[cfg(not(unix))]
    {
        false
    }
}

pub(super) fn lookup(name: &str) -> Option<Arc<Tzif>> {
    if let Some(database) = ACTIVE_DATABASE.with(|active| active.borrow().clone()) {
        return lookup_with(name, Some(&*database.provider), &database.cache);
    }
    PROVIDER.with(|provider| {
        let provider = provider.borrow();
        let provider = provider.as_ref().map(|provider| &**provider);
        CACHE.with(|cache| lookup_with(name, provider, cache))
    })
}

fn lookup_with(
    name: &str,
    provider: Option<&ProviderFn>,
    cache: &impl CacheStore,
) -> Option<Arc<Tzif>> {
    if cache.is_negative(name) {
        return None;
    }
    let provider_key = format!("provider:{name}");
    if let Some(timezone) = cache.get(&provider_key) {
        return Some(timezone);
    }
    if let Some(timezone) = provider
        .and_then(|load| load(name))
        .and_then(|bytes| Tzif::parse(&bytes).ok())
        .map(Arc::new)
    {
        cache.insert_positive(provider_key, timezone.clone());
        return Some(timezone);
    }

    #[cfg(unix)]
    {
        let root = std::path::Path::new("/usr/share/zoneinfo");
        if let Some(path) = resolve_system_path(root, name) {
            let key = system_cache_key(&path);
            if let Some(timezone) = cache.get(&key) {
                return Some(timezone);
            }
            if let Some(timezone) = read_system_path(&path) {
                cache.insert_positive(key, timezone.clone());
                return Some(timezone);
            }
        }
    }

    cache.insert_negative(name.to_owned());
    None
}

#[cfg(unix)]
fn system_cache_key(path: &std::path::Path) -> String {
    format!("system:{}", path.to_string_lossy())
}

#[cfg(unix)]
fn read_system_path(path: &std::path::Path) -> Option<Arc<Tzif>> {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| Tzif::parse(&bytes).ok())
        .map(Arc::new)
}

#[cfg(all(test, unix))]
fn lookup_system(name: &str) -> Option<Arc<Tzif>> {
    lookup_system_at(std::path::Path::new("/usr/share/zoneinfo"), name)
}

#[cfg(all(test, unix))]
fn lookup_system_at(root: &std::path::Path, name: &str) -> Option<Arc<Tzif>> {
    let path = resolve_system_path(root, name)?;
    read_system_path(&path)
}

#[cfg(unix)]
fn resolve_system_path(root: &std::path::Path, name: &str) -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};

    if name.is_empty()
        || name.starts_with('/')
        || name.contains("..")
        || name.contains('\\')
        || name.contains('\0')
    {
        return None;
    }
    let components: Vec<&str> = name.split('/').collect();
    if components
        .iter()
        .any(|part| part.is_empty() || *part == ".")
    {
        return None;
    }
    #[cfg(test)]
    SYSTEM_PROBES.with(|count| count.set(count.get() + 1));

    let canonical_root = std::fs::canonicalize(root).ok()?;
    let direct = canonical_root.join(name);
    if let Some(path) = canonical_file(&canonical_root, &direct) {
        return Some(path);
    }

    fn find(zone_root: &Path, directory: &Path, components: &[&str]) -> Option<PathBuf> {
        let wanted = *components.first()?;
        for entry in std::fs::read_dir(directory).ok()? {
            let Ok(entry) = entry else {
                continue;
            };
            if !entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(wanted)
            {
                continue;
            }
            let Ok(candidate) = std::fs::canonicalize(entry.path()) else {
                continue;
            };
            if !candidate.starts_with(zone_root) {
                continue;
            }
            if components.len() == 1 {
                if candidate.is_file() {
                    return Some(candidate);
                }
            } else if candidate.is_dir()
                && let Some(found) = find(zone_root, &candidate, &components[1..])
            {
                return Some(found);
            }
        }
        None
    }

    find(&canonical_root, &canonical_root, &components)
}

#[cfg(unix)]
fn canonical_file(
    root: &std::path::Path,
    candidate: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let canonical = std::fs::canonicalize(candidate).ok()?;
    (canonical.starts_with(root) && canonical.is_file()).then_some(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ext::core::date::Zone;
    use crate::ext::core::date::tzif_test_support::tzif;

    fn cet_tzif() -> Vec<u8> {
        tzif(
            b'2',
            &[],
            &[(3600, 0, 0), (7200, 1, 4)],
            b"CET\0CEST\0",
            Some("CET-1CEST,M3.5.0,M10.5.0/3"),
        )
    }

    #[test]
    fn provider_resolves_names_and_parses_tzif_v2() {
        let bytes = cet_tzif();
        set_tz_provider(Some(Box::new(move |name| {
            (name == "Test/Zone").then(|| bytes.clone())
        })));
        assert!(has_provider());
        let zone = Zone::parse("Test/Zone");
        assert!(zone.is_ok(), "{zone:?}");
        let info = zone.map(|zone| zone.info_at(1_719_792_000));
        assert_eq!(info.map(|info| (info.offset, info.dst)), Ok((7200, true)));
        assert!(Zone::parse("Nope/Zone").is_err());
        set_tz_provider(None);
        assert!(!has_provider());
        assert!(Zone::parse("Test/Zone").is_err());
    }

    #[test]
    fn missing_timezone_error_reflects_available_databases() {
        set_tz_provider(None);
        let error = Zone::parse("Unknown/Timezone").err().unwrap_or_default();
        assert!(
            error.contains("Unknown or bad timezone (Unknown/Timezone)"),
            "{error}"
        );
        if has_system_tzdb() {
            assert!(!error.contains("no timezone database"), "{error}");
        } else {
            assert!(error.contains("no timezone database"), "{error}");
        }
        assert!(Zone::parse("UTC").is_ok() && Zone::parse("+02:00").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn system_lookup_is_case_insensitive_and_rejects_unsafe_names() {
        for name in [
            "",
            "/etc/passwd",
            "../etc/passwd",
            "Europe/../Paris",
            "Europe\\Paris",
            "Europe/\0Paris",
        ] {
            assert!(lookup_system(name).is_none(), "{name:?}");
        }
        if lookup_system("Europe/Paris").is_some() {
            assert!(lookup_system("europe/paris").is_some());
        }
    }

    #[test]
    fn repeated_unknown_names_use_the_negative_cache() {
        set_tz_provider(None);
        let name = format!("NoSuchTimezone/{}", std::process::id());
        assert!(lookup(&name).is_none());
        #[cfg(unix)]
        let probes_after_first = SYSTEM_PROBES.with(std::cell::Cell::get);
        assert!(lookup(&name).is_none());
        #[cfg(unix)]
        assert_eq!(
            SYSTEM_PROBES.with(std::cell::Cell::get),
            probes_after_first,
            "the second miss should not probe the system database"
        );
    }

    #[cfg(unix)]
    #[test]
    fn case_spellings_share_one_canonical_cache_entry() {
        if !has_system_tzdb() {
            return;
        }
        set_tz_provider(None);
        for name in ["Europe/Paris", "europe/paris", "EUROPE/PARIS"] {
            assert!(Zone::parse(name).is_ok(), "{name}");
        }
        assert_eq!(CACHE.with(|cache| cache.borrow().positive.len()), 1);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_must_resolve_inside_the_zoneinfo_root() {
        use std::os::unix::fs::symlink;
        use std::sync::atomic::{AtomicUsize, Ordering};

        static NEXT_TEMP: AtomicUsize = AtomicUsize::new(0);
        let temp = std::env::temp_dir().join(format!(
            "twig-tzdata-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        let root = temp.join("zoneinfo");
        let outside = temp.join("outside");
        std::fs::create_dir_all(&root).expect("create test zoneinfo root");
        std::fs::create_dir_all(&outside).expect("create outside directory");
        let valid = tzif(0, &[], &[(0, 0, 0)], b"UTC\0", None);
        let outside_file = outside.join("Zone");
        std::fs::write(&outside_file, &valid).expect("write outside TZif fixture");
        symlink(&outside_file, root.join("Escape")).expect("create escaping symlink");
        let inside_file = root.join("Zone");
        std::fs::write(&inside_file, &valid).expect("write inside TZif fixture");
        symlink(&inside_file, root.join("Inside")).expect("create internal symlink");

        assert!(lookup_system_at(&root, "escape").is_none());
        assert!(lookup_system_at(&root, "Escape").is_none());
        assert!(lookup_system_at(&root, "inside").is_some());
        std::fs::remove_dir_all(temp).expect("remove test zoneinfo root");
    }

    #[test]
    fn cache_drops_entries_when_full() {
        let mut cache = TimezoneCache::default();
        for index in 0..CACHE_LIMIT + 10 {
            cache.insert_negative(format!("Missing/{index}"));
        }
        assert!(cache.len() <= CACHE_LIMIT);
    }
}
