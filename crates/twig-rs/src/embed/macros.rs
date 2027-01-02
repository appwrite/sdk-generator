//! The call-site macros. They expand in the caller's crate, so `env!("CARGO_MANIFEST_DIR")`,
//! `#[cfg(debug_assertions)]` and `include_str!` all refer to the caller.

/// A loader for the `*.twig` files below `dir` (relative to the calling crate's root, the
/// directory with `Cargo.toml`): read from disk in debug builds, embedded in release builds.
///
/// ```ignore
/// let mut env = twig_rs::Environment::new();
/// env.set_loader(twig_rs::templates!("templates"));
/// ```
///
/// Names are paths relative to `dir` with `/` separators in both modes. Adding or removing a
/// template in release builds needs a rebuild trigger, see `docs/embedding.md`.
#[macro_export]
macro_rules! templates {
    ($dir:literal) => {{
        #[cfg(debug_assertions)]
        let dir = $crate::embed::TemplateDir::disk(env!("CARGO_MANIFEST_DIR"), $dir);
        #[cfg(not(debug_assertions))]
        let dir = $crate::embed::TemplateDir::embedded($crate::embed::embed_dir!($dir));
        dir
    }};
}

/// Like [`templates!`](crate::templates) but always embeds (debug builds too): an
/// [`EmbeddedLoader`](crate::loader::EmbeddedLoader) over the `*.twig` files below `dir`.
#[macro_export]
macro_rules! embed_templates {
    ($dir:literal) => {
        $crate::loader::EmbeddedLoader::new($crate::embed::embed_dir!($dir))
    };
}

/// One template file, resolved relative to the Rust source file that calls the macro (like
/// `include_str!`). Expands to `(name, code)`; the name is the literal as written, or the
/// name after `as`. Feed it to any loader that takes pairs.
///
/// ```ignore
/// let loader = twig_rs::loader::ArrayLoader::with_templates([
///     twig_rs::template!("page.twig"),                    // name "page.twig"
///     twig_rs::template!("emails/welcome.twig" as "welcome"), // name "welcome"
/// ]);
/// ```
///
/// The file is part of the build (rustc tracks it), so editing it rebuilds the crate.
#[macro_export]
macro_rules! template {
    ($file:literal) => {
        ($file, include_str!($file))
    };
    ($file:literal as $name:literal) => {
        ($name, include_str!($file))
    };
}
