//! The files of `templates/`, which `build.rs` lists by their path in it.

use twig_rs::loader::EmbeddedLoader;

include!(concat!(env!("OUT_DIR"), "/templates.rs"));

/// What renders the templates.
pub fn loader() -> EmbeddedLoader {
    EmbeddedLoader::new(TEXTS)
}

/// The contents of a file that is copied instead of rendered.
pub fn read(name: &str) -> Option<&'static [u8]> {
    let text = TEXTS.binary_search_by_key(&name, |(path, _)| path).ok().map(|index| TEXTS[index].1.as_bytes());
    text.or_else(|| BINARIES.binary_search_by_key(&name, |(path, _)| path).ok().map(|index| BINARIES[index].1))
}
