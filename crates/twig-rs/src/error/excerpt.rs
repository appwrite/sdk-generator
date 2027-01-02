use super::Error;

/// One line of a [`source excerpt`](Error::source_excerpt).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLine {
    /// The 1-based line number in the template.
    pub number: usize,
    /// The line without its terminator.
    pub text: String,
    /// Whether this is the line the error points at.
    pub is_error_line: bool,
}

impl Error {
    /// The lines around the error: `context` before and after [`template_line`](Error::template_line),
    /// clamped. `None` without source or line. Lines split on `\n`, `\r\n` and `\r`.
    pub fn source_excerpt(&self, context: usize) -> Option<Vec<SourceLine>> {
        let source = self.source()?;
        let line = self.template_line().filter(|l| *l > 0)?;
        let code = source.code().replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<&str> = code.split('\n').collect();
        if line > lines.len() {
            return None;
        }
        let first = line.saturating_sub(context).max(1);
        let last = (line + context).min(lines.len());
        Some(
            (first..=last)
                .map(|number| SourceLine {
                    number,
                    text: lines[number - 1].to_owned(),
                    is_error_line: number == line,
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::{Error, Source};

    fn error_at(code: &str, line: usize) -> Error {
        Error::runtime("boom")
            .in_source(&Source::new(code, "t.twig"))
            .at_line(line)
    }

    #[test]
    fn excerpt_marks_the_error_line() {
        let e = error_at("a\nb\nc\nd\ne", 3);
        let ex = e.source_excerpt(1).unwrap_or_default();
        let texts: Vec<(&str, bool)> = ex
            .iter()
            .map(|l| (l.text.as_str(), l.is_error_line))
            .collect();
        assert_eq!(texts, [("b", false), ("c", true), ("d", false)]);
        assert_eq!(ex[0].number, 2);
    }

    #[test]
    fn excerpt_is_clamped_and_handles_crlf() {
        let e = error_at("a\r\nb\rc", 1);
        let ex = e.source_excerpt(5).unwrap_or_default();
        assert_eq!(
            ex.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(),
            ["a", "b", "c"]
        );
        assert_eq!(ex.len(), 3);
        assert!(ex[0].is_error_line);
        assert_eq!(e.source_excerpt(0).map(|v| v.len()), Some(1));
    }

    #[test]
    fn no_excerpt_without_source_or_line() {
        assert!(Error::runtime("x").at_line(1).source_excerpt(1).is_none());
        assert!(
            Error::runtime("x")
                .in_source(&Source::new("a", "t"))
                .source_excerpt(1)
                .is_none()
        );
        assert!(error_at("a", 0).source_excerpt(1).is_none());
        assert!(error_at("a\nb", 9).source_excerpt(1).is_none());
        assert!(error_at("a", 1).source().is_some());
    }
}
