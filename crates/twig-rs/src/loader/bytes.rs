use super::Loader;
use crate::charset::{self, CharsetCodec};
use crate::error::Error;
use crate::source::Source;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

/// Raw template bytes plus an optional per-template charset override.
type Entry = (Vec<u8>, Option<String>);

/// Templates held as bytes in some charset (GB18030, GBK, Big5, ISO-8859-1, ...), decoded to
/// UTF-8 when they are loaded.
pub struct BytesLoader {
    default_charset: String,
    codec: Option<Arc<dyn CharsetCodec>>,
    templates: RwLock<HashMap<String, Entry>>,
}

impl BytesLoader {
    /// `default_charset` applies to templates registered without their own charset.
    pub fn new(default_charset: impl Into<String>) -> Self {
        Self {
            default_charset: default_charset.into(),
            codec: None,
            templates: RwLock::new(HashMap::new()),
        }
    }

    /// Sets the codec used to decode this loader's templates.
    pub fn with_codec(mut self, codec: Arc<dyn CharsetCodec>) -> Self {
        self.codec = Some(codec);
        self
    }

    /// Registers `name`; `charset` overrides the loader default for this template only.
    pub fn set_template(
        &self,
        name: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
        charset: Option<&str>,
    ) {
        if let Ok(mut t) = self.templates.write() {
            t.insert(name.into(), (bytes.into(), charset.map(str::to_owned)));
        }
    }

    fn lookup(&self, name: &str) -> Option<(Vec<u8>, Option<String>)> {
        self.templates
            .read()
            .ok()
            .and_then(|t| t.get(name).cloned())
    }
}

impl Loader for BytesLoader {
    fn source(&self, name: &str) -> Result<Source, Error> {
        let Some((bytes, own)) = self.lookup(name) else {
            return Err(Error::loader(format!(
                "Template \"{name}\" is not defined."
            )));
        };
        let charset = own.as_deref().unwrap_or(&self.default_charset);
        Ok(Source::new(
            charset::decode_source(self.codec.as_deref(), &bytes, charset, name)?,
            name,
        ))
    }

    fn exists(&self, name: &str) -> bool {
        self.lookup(name).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_utf8_templates_and_reports_missing_or_malformed_sources() {
        let loader = BytesLoader::new("UTF-8");
        loader.set_template("valid", b"\xEF\xBB\xBFhello".to_vec(), None);
        loader.set_template("bad", b"ok\xFF".to_vec(), None);
        assert_eq!(
            loader
                .source("valid")
                .map(|source| source.code().to_owned())
                .ok()
                .as_deref(),
            Some("hello")
        );
        assert_eq!(
            loader
                .source("bad")
                .err()
                .map(|error| error.to_string())
                .as_deref(),
            Some("Template \"bad\" is not valid UTF-8: malformed input at byte 2."),
        );
        assert!(loader.source("missing").is_err());
        assert!(loader.exists("valid") && !loader.exists("missing"));
    }

    #[test]
    fn non_utf8_charset_requires_a_loader_codec() {
        let loader = BytesLoader::new("ISO-8859-1");
        loader.set_template("legacy", b"\xE9".to_vec(), None);
        let error = loader.source("legacy").err().map(|error| error.to_string());
        assert_eq!(
            error.as_deref(),
            Some("The charset \"ISO-8859-1\" is not supported.")
        );
    }
}
