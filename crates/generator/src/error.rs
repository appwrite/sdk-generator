use std::path::PathBuf;

/// Why an SDK was not generated.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The document names something that would not stay a name or a value in
    /// the generated source, or describes something the templates cannot say.
    #[error("{0}")]
    Specification(String),
    /// A template does not parse or render.
    #[error("{0}")]
    Template(#[from] twig_rs::Error),
    /// A destination leaves the directory of the SDK.
    #[error("Refusing to write outside the SDK directory: {0}")]
    Destination(String),
    /// A file could not be read or written.
    #[error("{}: {source}", path.display())]
    File {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        source: std::io::Error,
    },
}

/// The result of generating.
pub type Result<T> = std::result::Result<T, Error>;
