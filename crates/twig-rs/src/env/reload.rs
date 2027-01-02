use super::Environment;

/// Seconds since the Unix epoch.
///
/// `SystemTime::now()` panics on `wasm32-unknown-unknown`; epoch is a safe stand-in there
/// (only native loaders compare it with file times).
pub(crate) fn now_secs() -> i64 {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    {
        0
    }
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

impl Environment {
    /// With `auto_reload`, makes the loader forget its lookup caches (`Loader::clear_cache`), so
    /// templates that appeared, vanished or moved since the last lookup are seen. Called when a
    /// render starts and when a template is loaded or tested by name from outside a render;
    /// inside one render the loader's caches are used as they are.
    pub(crate) fn refresh_loader(&self) {
        if self.options().auto_reload
            && let Some(loader) = &self.loader
        {
            loader.clear_cache();
        }
    }

    /// Whether the cached `name` loaded at `time` is still current (one `Loader::is_fresh` call).
    /// A loader error counts as stale so the reload reports the real error.
    pub(crate) fn reload_is_fresh(&self, name: &str, time: i64) -> bool {
        self.loader
            .as_ref()
            .is_some_and(|l| l.is_fresh(name, time).unwrap_or(false))
    }
}
