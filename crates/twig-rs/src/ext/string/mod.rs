//! String filters and helpers for the chainable `UnicodeString` value.

use crate::env::{Extension, Filter};
use crate::error::Error;
use crate::runtime::{Natives, Params};
use crate::sync::MaybeSendSync;
use crate::value::{Value, php};
use std::sync::Arc;

mod grapheme;
#[cfg(test)]
mod oracle_tests;
mod slug;
mod translit;
mod unicode;
use slug::slugify;
pub use unicode::UnicodeString;
use unicode::string_object;

/// A host slugger: `(text, separator, locale)` to slug.
#[cfg(not(all(target_arch = "wasm32", not(target_feature = "atomics"))))]
type Slugger = Arc<dyn Fn(&str, &str, Option<&str>) -> String + Send + Sync>;
/// A host slugger: `(text, separator, locale)` to slug.
#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
type Slugger = Arc<dyn Fn(&str, &str, Option<&str>) -> String>;

/// The `string` extension, providing `slug` and `u` filters.
///
/// The built-in slugger follows Symfony's `AsciiSlugger`, which upstream uses, for Latin,
/// Cyrillic, Greek, Georgian, Armenian, Hebrew and Arabic text: the same steps in the same
/// order, with ICU's transliteration rules for those scripts and the locales that select them
/// (`ru`, `uk`, `be`, `bg`, `sr`, `mk`, `kk`, `ky`, `mn`, `az`, `tk`, `uz`, `el`, `ka`, `hy`,
/// `he`, `ar`, `fa`, `ps`, plus `de` and `en`). It is checked against PHP with intl (ICU 76.1)
/// and glibc `iconv`. Other scripts, such as Han, Hangul, kana or Thai, have no rules here
/// and separate words, where upstream transliterates them; a host that needs those supplies
/// its own slugger with [`with_slugger`](Self::with_slugger), which
/// is the `SluggerInterface` argument of `Twig\Extra\String\StringExtension`.
#[derive(Clone, Default)]
pub struct StringExtension {
    slugger: Option<Slugger>,
}

impl StringExtension {
    /// The extension with the built-in slugger.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the slugger behind the `slug` filter. It is called with the text, the
    /// separator and the `locale` argument of the filter (`None` when the template gave none).
    ///
    /// ```
    /// use twig_rs::ext::StringExtension;
    ///
    /// // Own rules for Russian, the built-in slugger for everything else.
    /// let extension = StringExtension::new().with_slugger(|text, separator, locale| {
    ///     if locale == Some("ru") {
    ///         text.replace('щ', "shch").replace(' ', separator)
    ///     } else {
    ///         StringExtension::default_slug(text, separator, locale)
    ///     }
    /// });
    /// # let _ = extension;
    /// ```
    pub fn with_slugger(
        mut self,
        slugger: impl Fn(&str, &str, Option<&str>) -> String + MaybeSendSync + 'static,
    ) -> Self {
        self.slugger = Some(Arc::new(slugger));
        self
    }

    /// What the built-in slugger makes of `text`, for a replacement that handles only some
    /// inputs itself.
    pub fn default_slug(text: &str, separator: &str, locale: Option<&str>) -> String {
        slugify(text, separator, locale)
    }
}

impl std::fmt::Debug for StringExtension {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StringExtension")
            .field("custom_slugger", &self.slugger.is_some())
            .finish()
    }
}

impl Extension for StringExtension {
    fn name(&self) -> &str {
        "string"
    }

    fn filters(&self) -> Vec<Filter> {
        vec![Filter::new("slug"), Filter::new("u")]
    }

    fn register_natives(&self, natives: &mut Natives) {
        let slugger = self.slugger.clone();
        natives.filter(
            "slug",
            Params::new()
                .req("value")
                .opt("separator", "-")
                .opt("locale", Value::Null),
            move |call, args| {
                let value = php::to_php_string(&call.interp.environment_access(), &args[0])
                    .map_err(Error::from)?;
                let separator = php::to_php_string(&call.interp.environment_access(), &args[1])
                    .map_err(Error::from)?;
                let locale = match &args[2] {
                    Value::Null => None,
                    value => Some(
                        php::to_php_string(&call.interp.environment_access(), value)
                            .map_err(Error::from)?,
                    ),
                };
                let locale = locale.as_deref();
                Ok(Value::from(match &slugger {
                    Some(slugger) => slugger(&value, &separator, locale),
                    None => slugify(&value, &separator, locale),
                }))
            },
        );
        natives.filter("u", Params::new().req("value"), |call, args| {
            let value = php::to_php_string(&call.interp.environment_access(), &args[0])
                .map_err(Error::from)?;
            Ok(string_object(value))
        });
    }
}

fn split_words(value: &str) -> Vec<String> {
    let chars: Vec<char> = value.chars().collect();
    let mut words = Vec::new();
    let mut word = String::new();
    for (index, ch) in chars.iter().copied().enumerate() {
        let previous = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
        let next = chars.get(index + 1).copied();
        let boundary = !word.is_empty()
            && ch.is_uppercase()
            && (previous.is_some_and(char::is_lowercase)
                || previous.is_some_and(char::is_numeric)
                || next.is_some_and(char::is_lowercase));
        if (!ch.is_alphanumeric() || boundary) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if ch.is_alphanumeric() {
            word.push(ch);
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

fn title(value: &str, all_words: bool) -> String {
    let mut result = String::with_capacity(value.len());
    let mut start = true;
    for (index, ch) in value.chars().enumerate() {
        let capitalize = if all_words {
            let first = start && ch.is_alphanumeric();
            start = !ch.is_alphanumeric();
            first
        } else {
            index == 0
        };
        if capitalize {
            result.extend(ch.to_uppercase());
        } else {
            result.push(ch);
        }
    }
    result
}

fn is_whitespace_cluster(cluster: &str) -> bool {
    cluster.chars().all(char::is_whitespace)
}

fn wordwrap(value: &str, width: usize, break_text: &str, cut: bool) -> String {
    let mut output = String::with_capacity(value.len());
    for (index, paragraph) in value.split('\n').enumerate() {
        if index > 0 {
            output.push('\n');
        }
        let mut line_width = 0;
        let mut cursor = 0;
        while cursor < paragraph.len() {
            let rest = &paragraph[cursor..];
            let mut clusters = grapheme::Graphemes::new(rest).peekable();
            let mut spaces_width = 0;
            let mut word_start = 0;
            while let Some(range) = clusters.peek() {
                if !is_whitespace_cluster(&rest[range.clone()]) {
                    break;
                }
                word_start = range.end;
                spaces_width += 1;
                clusters.next();
            }
            if word_start == rest.len() {
                output.push_str(rest);
                break;
            }
            let word_tail = &rest[word_start..];
            let mut word_clusters = grapheme::Graphemes::new(word_tail).peekable();
            let mut word_end = 0;
            let mut word_width = 0;
            while let Some(range) = word_clusters.peek() {
                if is_whitespace_cluster(&word_tail[range.clone()]) {
                    break;
                }
                word_end = range.end;
                word_width += 1;
                word_clusters.next();
            }
            if line_width > 0 && line_width + spaces_width + word_width > width {
                output.push_str(break_text);
                line_width = 0;
            } else {
                output.push_str(&rest[..word_start]);
                line_width += spaces_width;
            }
            let word = &word_tail[..word_end];
            if cut {
                let mut chunks = grapheme::Graphemes::new(word).peekable();
                let mut chunk_start = 0;
                let mut chunk_width = 0;
                while let Some(range) = chunks.next() {
                    chunk_width += 1;
                    if chunk_width == width && chunks.peek().is_some() {
                        output.push_str(&word[chunk_start..range.end]);
                        output.push_str(break_text);
                        chunk_start = range.end;
                        chunk_width = 0;
                        line_width = 0;
                    }
                }
                output.push_str(&word[chunk_start..]);
                line_width += chunk_width;
            } else {
                output.push_str(word);
                line_width += word_width;
            }
            cursor += word_start + word_end;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_and_slug() {
        let extension = StringExtension::new();
        assert_eq!(extension.name(), "string");
        assert_eq!(
            extension
                .filters()
                .iter()
                .map(|filter| filter.name())
                .collect::<Vec<_>>(),
            ["slug", "u"]
        );
        let mut natives = Natives::default();
        extension.register_natives(&mut natives);
        assert!(natives.get_filter("slug").is_some() && natives.get_filter("u").is_some());
        assert_eq!(
            slugify("Crème brûlée — Æsir & Straße!", "-", None),
            "Creme-brulee-AEsir-Strasse"
        );
        assert_eq!(
            slugify("ÄÁÀÂÃÅ ÖÓÒÔÕØ ÜÚÙÛ ÉÈÊË ÍÌÎÏ Ñ Ç ÝŸ Ž Š Č Ł", "_", None),
            "AAAAAA_OOOOOO_UUUU_EEEE_IIII_N_C_YY_Z_S_C_L"
        );
        assert_eq!(slugify("a---b", "", None), "ab");
    }

    #[test]
    fn a_host_slugger_replaces_the_built_in_one() {
        let extension =
            StringExtension::new().with_slugger(|text, separator, locale| match locale {
                Some("ru") => format!("ru{separator}{}", text.chars().count()),
                _ => StringExtension::default_slug(text, separator, locale),
            });
        assert_eq!(
            format!("{extension:?}"),
            "StringExtension { custom_slugger: true }"
        );
        let mut environment = crate::Environment::new();
        environment
            .add_extension(extension)
            .expect("register string extension");
        for (template, expected) in [
            // The host sees the text, the separator and the locale as the template gave them.
            ("{{ 'Привет мир'|slug('_', 'ru') }}", "ru_10"),
            // It can hand everything else to the built-in slugger.
            ("{{ 'Crème brûlée'|slug }}", "Creme-brulee"),
            ("{{ 'Ärger'|slug('-', 'de') }}", "Aerger"),
        ] {
            let rendered = environment
                .create_template(template)
                .and_then(|template| template.render(crate::Array::new()))
                .expect("render");
            assert_eq!(rendered, expected, "{template}");
        }
        assert_eq!(StringExtension::default_slug("a b", "+", None), "a+b");
    }

    #[test]
    fn slug_and_string_fixtures_render_through_environment() {
        let mut environment = crate::Environment::new();
        environment
            .add_extension(StringExtension::new())
            .expect("register string extension");
        for (template, expected) in [
            // Upstream `slug.test` and `string.test`.
            ("{{ 'Wôrķšƥáçè ~~sèťtïñğš~~'|slug }}", "Workspace-settings"),
            (
                "{{ 'Wôrķšƥáçè ~~sèťtïñğš~~'|slug('/') }}",
                "Workspace/settings",
            ),
            (
                "{{ 'Symfony String + Twig = <3'|u.wordwrap(5).upper|raw }}",
                "SYMFONY\nSTRING\n+\nTWIG\n= <3",
            ),
            (
                "{{ 'SymfonyStringWithTwig'|u.snake }}",
                "symfony_string_with_twig",
            ),
            (
                "{{ 'symfony_string with twig'|u.camel.title }}",
                "SymfonyStringWithTwig",
            ),
            ("{{ 'Lorem ipsum'|u.truncate(8, '...') }}", "Lorem..."),
            // German rules apply only with a `de` locale.
            (
                "{{ 'Ärger ÖL Übung Straße'|slug('-', 'de_DE') }}",
                "Aerger-OEL-Uebung-Strasse",
            ),
            (
                "{{ 'Ärger ÖL Übung Straße'|slug }}",
                "Arger-OL-Ubung-Strasse",
            ),
            // Pangrams, without a locale and with one, as Symfony's AsciiSlugger answers them
            // (`tests/data/slug` holds the full oracle).
            (
                "{{ 'Съешь же ещё этих мягких французских булок, да выпей чаю'|slug }}",
                "S-es-ze-ese-etih-magkih-francuzskih-bulok-da-vypej-cau",
            ),
            (
                "{{ 'Съешь же ещё этих мягких французских булок, да выпей чаю'|slug('-', 'ru') }}",
                "S-yesh-zhe-yeshche-etikh-myagkikh-frantsuzskikh-bulok-da-vypei-chayu",
            ),
            ("{{ 'Ґанок, їжі є!'|slug('_') }}", "Ganok_izi_e"),
            ("{{ 'Ґанок, їжі є!'|slug('_', 'uk') }}", "Ganok_izhi_ye"),
            (
                "{{ 'Ξεσκεπάζω την ψυχοφθόρα βδελυγμία'|slug }}",
                "Xeskepazo-ten-psychophthora-bdelygmia",
            ),
            (
                "{{ 'Ξεσκεπάζω την ψυχοφθόρα βδελυγμία'|slug('-', 'el') }}",
                "Xeskepazo-tin-psikhofthora-vdheligmia",
            ),
            (
                "{{ 'fish & chips @ home'|slug('-', 'en') }}",
                "fish-and-chips-at-home",
            ),
            (
                "{{ 'საქართველო, თბილისი და ქუთაისი'|slug }}",
                "sakartvelo-tbilisi-da-kutaisi",
            ),
            (
                "{{ 'Հայաստանի Հանրապետություն, Երևան'|slug('-', 'hy') }}",
                "Hayastani-Hanrapetut-yun-Yerevan",
            ),
            (
                "{{ 'שלום עולם, ירושלים ותל אביב'|slug('-', 'he') }}",
                "slwm-wlm-yrwslym-wtl-vyv",
            ),
            (
                "{{ 'مرحبا بالعالم، القاهرة والرياض'|slug }}",
                "mrhba-bal-alm-alqahrt-walryad",
            ),
            (
                "{{ 'سلام دنیا، تهران و اصفهان'|slug('-', 'fa') }}",
                "slam-dnya-thran-v-sfhan",
            ),
        ] {
            let rendered = environment
                .create_template(template)
                .and_then(|template| template.render(crate::value::Array::new()))
                .expect("render");
            assert_eq!(rendered, expected, "{template}");
        }
    }
}
