//! `Twig\Markup`: content marked as safe for some escaping strategies.

/// A string known to be safe for the listed strategies (`["all"]` for every one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Markup {
    content: String,
    safe: Vec<String>,
}

impl Markup {
    /// Safe for every strategy.
    pub fn new(content: impl Into<String>) -> Self {
        Self::safe_for(content, &["all"])
    }

    /// Content that is already escaped for `strategies`.
    pub fn safe_for(content: impl Into<String>, strategies: &[&str]) -> Self {
        Markup {
            content: content.into(),
            safe: strategies.iter().map(|s| (*s).to_owned()).collect(),
        }
    }

    /// The text.
    pub fn content(&self) -> &str {
        &self.content
    }

    /// The strategies the text is safe for.
    pub fn strategies(&self) -> &[String] {
        &self.safe
    }

    /// `Markup::withContent()`: same safety, new content.
    pub fn with_content(&self, content: impl Into<String>) -> Markup {
        Markup {
            content: content.into(),
            safe: self.safe.clone(),
        }
    }

    /// `Markup::isSafeFor()`.
    pub fn is_safe_for(&self, strategy: &str) -> bool {
        self.safe.iter().any(|d| {
            d == "all" || d == strategy || crate::escaper::implied_strategies(d).contains(&strategy)
        })
    }

    /// `count()`: the length in characters.
    pub fn len(&self) -> usize {
        self.content.chars().count()
    }

    /// Whether the text is empty.
    pub fn is_empty(&self) -> bool {
        self.content.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safety_rules() {
        let all = Markup::new("<b>");
        assert!(all.is_safe_for("js"));
        let html = Markup::safe_for("<b>", &["html"]);
        assert!(html.is_safe_for("html") && !html.is_safe_for("html_attr_relaxed"));
        assert!(!html.is_safe_for("js"));
        let attr = Markup::safe_for("x", &["html_attr"]);
        assert!(attr.is_safe_for("html_attr_relaxed") && attr.is_safe_for("html"));
        let relaxed = Markup::safe_for("x", &["html_attr_relaxed"]);
        assert!(relaxed.is_safe_for("html") && !relaxed.is_safe_for("html_attr"));
        assert_eq!(html.with_content("a").strategies(), ["html"]);
        assert_eq!(html.with_content("é").len(), 1);
        assert!(!html.is_empty());
        assert!(Markup::new("").is_empty());
        assert_eq!(all.content(), "<b>");
    }

    /// `MarkupTest::testContentIsSafeForTheGivenStrategies()` and friends.
    #[test]
    fn markup_test_port() {
        assert!(Markup::new("<br />").is_safe_for("js"));
        let rows: [(bool, &[&str], &str); 7] = [
            (true, &["all"], "js"),
            (true, &["html", "js"], "js"),
            (false, &["html", "js"], "css"),
            (true, &["html_attr"], "html"),
            (true, &["html_attr"], "html_attr_relaxed"),
            (false, &["html"], "html_attr"),
            (false, &[], "html"),
        ];
        for (safe, strategies, strategy) in rows {
            assert_eq!(
                Markup::safe_for("<br />", strategies).is_safe_for(strategy),
                safe,
                "{strategies:?} for {strategy}"
            );
        }
        let m = Markup::safe_for("<br />", &["html"]).with_content("<hr />");
        assert_eq!(m.content(), "<hr />");
        assert!(m.is_safe_for("html") && !m.is_safe_for("js"));
    }
}
