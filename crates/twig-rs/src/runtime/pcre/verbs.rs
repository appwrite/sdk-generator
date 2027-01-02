//! Leading PCRE2 option settings such as `(*UTF8)` and `(*LIMIT_MATCH=n)`.

use crate::error::Error;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Options {
    pub match_limit: Option<usize>,
}

/// Strips `(*NAME)` / `(*NAME=n)` settings from the start of `body`.
/// `LIMIT_MATCH=n` is honoured; `UTF8`, `UTF`, `UCP`, `NO_JIT`, `NO_START_OPT`, `NO_AUTO_POSSESS`
/// are accepted as no-ops; everything else is `NotImplemented`.
pub(super) fn leading_verbs(mut body: &str) -> Result<(Options, &str), Error> {
    let mut options = Options::default();
    while let Some(rest) = body.strip_prefix("(*") {
        let Some(close) = rest.find(')') else {
            break;
        };
        let setting = &rest[..close];
        let (name, value) = match setting.split_once('=') {
            Some((n, v)) => (n, Some(v)),
            None => (setting, None),
        };
        match (name, value) {
            ("LIMIT_MATCH", Some(v)) => match v.parse::<usize>() {
                Ok(n) => options.match_limit = Some(n),
                Err(_) => break,
            },
            ("UTF8" | "UTF" | "UCP" | "NO_JIT" | "NO_START_OPT" | "NO_AUTO_POSSESS", None) => {}
            // `(*FAIL)`, `(*SKIP)` and friends are in the body, not leading settings.
            ("FAIL" | "F" | "ACCEPT" | "COMMIT" | "PRUNE" | "SKIP" | "THEN", _) => break,
            _ => {
                return Err(Error::not_implemented(format!("PCRE verb (*{setting})")));
            }
        }
        body = &rest[close + 1..];
    }
    Ok((options, body))
}
