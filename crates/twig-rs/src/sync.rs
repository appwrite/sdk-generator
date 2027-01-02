//! `MaybeSendSync`: `Send + Sync` everywhere except single-threaded WebAssembly.
//!
//! Host callables must be `Send + Sync` natively. On `wasm32` without `atomics` there is one thread and
//! JS handles are not `Send`, so the bound is empty (no `unsafe impl Send` in the glue crate).

/// `Send + Sync` off single-threaded wasm, no requirement on it.
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
pub trait MaybeSendSync: Send + Sync {}

#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
impl<T: ?Sized + Send + Sync> MaybeSendSync for T {}

/// `Send + Sync` off single-threaded wasm, no requirement on it.
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
pub trait MaybeSendSync {}

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
impl<T: ?Sized> MaybeSendSync for T {}

#[cfg(test)]
mod tests {
    use super::MaybeSendSync;

    fn needs<T: MaybeSendSync>() {}

    #[test]
    fn plain_data_satisfies_the_bound() {
        needs::<String>();
        needs::<std::sync::Arc<Vec<u8>>>();
    }
}
