//! HTML-safe obfuscation filters for e-mail addresses and outgoing links.
//!
//! Obfuscation is a deterrent to simple crawlers, not a security boundary. The default entity mode
//! uses character references only and does not require JavaScript. Script mode stores destinations
//! as lowercase hexadecimal UTF-8 bytes in `data-twig-url` (and fallback text in
//! `data-twig-text`); the Twig `obfuscate_script` function decodes them after DOM content loads.
//! Its script validates each decoded URL against the configured scheme policy before restoring it.

mod script;
#[cfg(test)]
mod tests;

use crate::env::{CallableOptions, Extension, Filter, Function};
use crate::error::Error;
use crate::ext::UrlSchemes;
use crate::runtime::{Call, Natives, Params};
use crate::value::{Array, Key, Value, php};
use std::borrow::Cow;

const DEFAULT_SEED: u64 = 0x7462_7769_672d_7273;
const DEFAULT_REL: &str = "nofollow noopener noreferrer";

/// How obfuscated anchors are activated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObfuscateMode {
    /// Use a mix of decimal and hexadecimal character references without JavaScript.
    #[default]
    Entities,
    /// Store destinations in hexadecimal data attributes, restored by the Twig `obfuscate_script` function.
    Script,
}

/// Registers filters that obfuscate text, e-mail addresses and outgoing links.
///
/// This is only a deterrent to simple crawlers, not a security boundary. Keep destinations and
/// attribute values under application control. The default seed is fixed; choose another seed to
/// vary output, while identical inputs and seeds remain deterministic for caching and tests.
#[derive(Debug, Clone)]
pub struct ObfuscateExtension {
    seed: u64,
    url_schemes: UrlSchemes,
    rel: String,
    mode: ObfuscateMode,
}

impl ObfuscateExtension {
    /// Creates an extension using entity obfuscation, a fixed seed and the default URL policy.
    pub fn new() -> Self {
        Self {
            seed: DEFAULT_SEED,
            url_schemes: UrlSchemes::new(),
            rel: String::from(DEFAULT_REL),
            mode: ObfuscateMode::Entities,
        }
    }

    /// Selects the deterministic seed used to choose character-reference forms.
    pub fn seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Selects which URL destinations may become links.
    pub fn url_schemes(mut self, schemes: UrlSchemes) -> Self {
        self.url_schemes = schemes;
        self
    }

    /// Sets the default `rel` value on obfuscated outgoing links.
    pub fn rel(mut self, rel: &str) -> Self {
        self.rel.clear();
        self.rel.push_str(rel);
        self
    }

    /// Selects entity-only (default) or JavaScript-assisted obfuscation.
    pub fn mode(mut self, mode: ObfuscateMode) -> Self {
        self.mode = mode;
        self
    }
}

impl Default for ObfuscateExtension {
    fn default() -> Self {
        Self::new()
    }
}

impl Extension for ObfuscateExtension {
    fn name(&self) -> &str {
        "obfuscate"
    }

    fn filters(&self) -> Vec<Filter> {
        vec![
            Filter::new("obfuscate").is_safe(&["html"]),
            Filter::new("obfuscate_email").is_safe(&["html"]),
            Filter::new("obfuscate_link").is_safe(&["html"]),
        ]
    }

    fn functions(&self) -> Vec<Function> {
        vec![Function::with_options(
            "obfuscate_script",
            CallableOptions {
                is_safe: Some(vec![String::from("html")]),
                ..CallableOptions::default()
            },
        )]
    }

    fn register_natives(&self, natives: &mut Natives) {
        let seed = self.seed;
        natives.filter(
            "obfuscate",
            Params::new().req("value"),
            move |call, args| {
                let value = as_text(call, &args[0])?;
                let mut output = String::with_capacity(value.len().saturating_mul(8));
                push_obfuscated(value.as_ref(), seed, &mut output);
                Ok(Value::from(output))
            },
        );

        let extension = self.clone();
        natives.filter(
            "obfuscate_email",
            Params::new()
                .req("address")
                .opt("label", Value::Null)
                .opt("attributes", Value::array(Array::new())),
            move |call, args| {
                let address = as_text(call, &args[0])?;
                if !plausible_email(address.as_ref()) {
                    return Err(call.error(
                        "The `obfuscate_email` filter requires a plausible e-mail address.",
                    ));
                }
                let label = optional_text(call, &args[1])?;
                let attributes = attributes(&args[2], "obfuscate_email", call)?;
                let mut url = String::with_capacity("mailto:".len() + address.len());
                url.push_str("mailto:");
                url.push_str(address.as_ref());
                let output = render_anchor(
                    &extension,
                    call,
                    &url,
                    label.as_deref(),
                    address.as_ref(),
                    true,
                    attributes,
                )?;
                Ok(Value::from(output))
            },
        );

        let extension = self.clone();
        natives.filter(
            "obfuscate_link",
            Params::new()
                .req("url")
                .opt("label", Value::Null)
                .opt("attributes", Value::array(Array::new())),
            move |call, args| {
                let url = as_text(call, &args[0])?;
                let label = optional_text(call, &args[1])?;
                let attributes = attributes(&args[2], "obfuscate_link", call)?;
                let output = render_anchor(
                    &extension,
                    call,
                    url.as_ref(),
                    label.as_deref(),
                    url.as_ref(),
                    false,
                    attributes,
                )?;
                Ok(Value::from(output))
            },
        );

        let extension = self.clone();
        natives.function(
            "obfuscate_script",
            Params::new().opt("nonce", Value::Null),
            move |call, args| {
                let nonce = optional_text(call, &args[0])?;
                Ok(Value::from(script::script(&extension, nonce.as_deref())))
            },
        );
    }
}

/// The value as text. Objects are stringified through the caller's access policy, so a sandbox
/// decides whether `__toString` may run.
fn as_text<'a>(call: &Call<'_, '_>, value: &'a Value) -> Result<Cow<'a, str>, Error> {
    match value.as_str() {
        Some(text) => Ok(Cow::Borrowed(text)),
        None => php::to_php_string(&call.interp.environment_access(), value)
            .map(Cow::Owned)
            .map_err(Error::from),
    }
}

fn optional_text<'a>(call: &Call<'_, '_>, value: &'a Value) -> Result<Option<Cow<'a, str>>, Error> {
    if value.is_null() {
        Ok(None)
    } else {
        as_text(call, value).map(Some)
    }
}

fn attributes<'a>(
    value: &'a Value,
    filter: &str,
    call: &Call<'_, '_>,
) -> Result<Option<&'a Array>, Error> {
    match value {
        Value::Null => Ok(None),
        Value::Array(attributes) => Ok(Some(attributes)),
        _ => Err(call.error(format!(
            "The `attributes` parameter of the `{filter}` filter must be an array or null."
        ))),
    }
}

fn plausible_email(address: &str) -> bool {
    let mut parts = address.split('@');
    let Some(local) = parts.next() else {
        return false;
    };
    let Some(domain) = parts.next() else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && parts.next().is_none()
        && !address
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
}

fn render_anchor(
    extension: &ObfuscateExtension,
    call: &Call<'_, '_>,
    url: &str,
    label: Option<&str>,
    fallback: &str,
    email: bool,
    attributes: Option<&Array>,
) -> Result<String, Error> {
    let filter = if email {
        "obfuscate_email"
    } else {
        "obfuscate_link"
    };
    let mut rel_override = None;
    if let Some(attributes) = attributes {
        for (key, value) in attributes.iter() {
            let name = match key {
                Key::Str(name) => name.as_ref(),
                Key::Int(_) => "",
            };
            if !valid_attribute_name(name) || name.eq_ignore_ascii_case("href") {
                return Err(call.error(format!(
                    "The `{filter}` filter received an invalid or reserved attribute name {name:?}."
                )));
            }
            if extension.mode == ObfuscateMode::Script
                && (name.eq_ignore_ascii_case("data-twig-url")
                    || name.eq_ignore_ascii_case("data-twig-text"))
            {
                return Err(call.error(format!(
                    "The `{filter}` filter reserves {name:?} in script mode."
                )));
            }
            if name.eq_ignore_ascii_case("rel") {
                rel_override = Some(value);
            }
        }
    }

    let display = label.unwrap_or(fallback);
    if !extension.url_schemes.is_allowed(url) {
        let mut output = String::with_capacity(display.len().saturating_mul(6));
        push_html_text(display, &mut output);
        return Ok(output);
    }

    let input_capacity = url.len().saturating_add(display.len());
    let mut output = String::with_capacity(
        input_capacity
            .saturating_mul(8)
            .saturating_add(extension.rel.len())
            .saturating_add(64),
    );
    output.push_str("<a");
    match extension.mode {
        ObfuscateMode::Entities => {
            output.push_str(" href=\"");
            push_obfuscated(url, extension.seed, &mut output);
            output.push('"');
        }
        ObfuscateMode::Script => {
            output.push_str(" data-twig-url=\"");
            push_hex(url.as_bytes(), &mut output);
            output.push('"');
            if label.is_none() {
                output.push_str(" data-twig-text=\"");
                push_hex(fallback.as_bytes(), &mut output);
                output.push('"');
            }
        }
    }

    if let Some(rel) = rel_override {
        output.push_str(" rel=\"");
        let rel = as_text(call, rel)?;
        push_html_attribute(rel.as_ref(), &mut output);
        output.push('"');
    } else if !extension.rel.is_empty() {
        output.push_str(" rel=\"");
        push_html_attribute(&extension.rel, &mut output);
        output.push('"');
    }

    if let Some(attributes) = attributes {
        for (key, value) in attributes.iter() {
            let Key::Str(name) = key else {
                continue;
            };
            if name.eq_ignore_ascii_case("rel") {
                continue;
            }
            let value = as_text(call, value)?;
            output.push(' ');
            output.push_str(name);
            output.push_str("=\"");
            push_html_attribute(value.as_ref(), &mut output);
            output.push('"');
        }
    }
    output.push('>');
    if extension.mode == ObfuscateMode::Script && label.is_none() {
        push_human_fallback(fallback, email, &mut output);
    } else {
        push_obfuscated(display, extension.seed, &mut output);
    }
    output.push_str("</a>");
    Ok(output)
}

fn valid_attribute_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || matches!(byte, b'_' | b':'))
        && bytes
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b':' | b'.' | b'-'))
}

fn push_obfuscated(value: &str, seed: u64, output: &mut String) {
    // The input takes part in the seed, so which characters stay literal differs per value.
    let mut random = seed ^ crate::hash::xxh3::xxh3_64(value.as_bytes());
    for character in value.chars() {
        random = splitmix64(random);
        let force_reference = matches!(character, '@' | '.' | ':' | '&' | '<' | '>' | '\'' | '"');
        match (force_reference, random % 3) {
            (false, 0) => output.push(character),
            (_, choice) => {
                output.push_str("&#");
                if choice == 2 {
                    output.push('x');
                    push_hex_number(character as u32, output);
                } else {
                    push_decimal_number(character as u32, output);
                }
                output.push(';');
            }
        }
    }
}

fn splitmix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut mixed = value;
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    mixed ^ (mixed >> 31)
}

fn push_decimal_number(mut value: u32, output: &mut String) {
    let mut digits = [0_u8; 10];
    let mut length = 0;
    loop {
        digits[length] = b'0' + (value % 10) as u8;
        length += 1;
        value /= 10;
        if value == 0 {
            break;
        }
    }
    for digit in digits[..length].iter().rev() {
        output.push(char::from(*digit));
    }
}

fn push_hex_number(mut value: u32, output: &mut String) {
    let mut digits = [0_u8; 8];
    let mut length = 0;
    loop {
        let digit = (value % 16) as u8;
        digits[length] = if digit < 10 {
            b'0' + digit
        } else {
            b'a' + digit - 10
        };
        length += 1;
        value /= 16;
        if value == 0 {
            break;
        }
    }
    for digit in digits[..length].iter().rev() {
        output.push(char::from(*digit));
    }
}

fn push_hex(bytes: &[u8], output: &mut String) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    for byte in bytes {
        output.push(char::from(HEX[usize::from(byte >> 4)]));
        output.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
}

fn push_html_text(value: &str, output: &mut String) {
    for character in value.chars() {
        push_html_character(character, output);
    }
}

fn push_html_character(character: char, output: &mut String) {
    match character {
        '&' => output.push_str("&amp;"),
        '<' => output.push_str("&lt;"),
        '>' => output.push_str("&gt;"),
        '"' => output.push_str("&quot;"),
        '\'' => output.push_str("&#39;"),
        _ => output.push(character),
    }
}

fn push_html_attribute(value: &str, output: &mut String) {
    push_html_text(value, output);
}

fn push_human_fallback(value: &str, email: bool, output: &mut String) {
    for character in value.chars() {
        match character {
            '@' => output.push_str(" [at] "),
            '.' => output.push_str(" [dot] "),
            ':' => output.push_str(" [colon] "),
            '/' if !email => output.push_str(" [slash] "),
            character => push_html_character(character, output),
        }
    }
}
