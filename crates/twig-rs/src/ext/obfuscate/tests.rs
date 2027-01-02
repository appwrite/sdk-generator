use super::*;
use crate::env::Autoescape;
use crate::{Array, Environment};

fn render(
    template: &str,
    extension: ObfuscateExtension,
    autoescape: Autoescape,
) -> Result<String, Error> {
    let mut environment = Environment::builder()
        .autoescape(autoescape)
        .build()
        .expect("environment builds");
    environment
        .add_extension(extension)
        .expect("obfuscation extension registers");
    environment.create_template(template)?.render(Array::new())
}

fn decode_references(input: &str) -> String {
    let mut output = String::new();
    let mut rest = input;
    while let Some(reference) = rest.find("&#") {
        output.push_str(&rest[..reference]);
        let after = &rest[reference + 2..];
        let Some(end) = after.find(';') else {
            panic!("unterminated character reference: {rest:?}");
        };
        let number = &after[..end];
        let codepoint = if let Some(hex) = number.strip_prefix('x') {
            u32::from_str_radix(hex, 16).expect("hex reference")
        } else {
            number.parse().expect("decimal reference")
        };
        output.push(char::from_u32(codepoint).expect("valid character reference"));
        rest = &after[end + 1..];
    }
    output.push_str(rest);
    output
}

fn attribute<'a>(markup: &'a str, name: &str) -> &'a str {
    let start = markup.find(name).expect("attribute exists") + name.len();
    let value = &markup[start..];
    let value = value.strip_prefix("=\"").expect("quoted attribute");
    &value[..value.find('"').expect("attribute terminator")]
}

fn hex_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let digit = |byte: u8| match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            _ => panic!("unexpected hex digit"),
        };
        decoded.push(digit(pair[0]) * 16 + digit(pair[1]));
    }
    String::from_utf8(decoded).expect("UTF-8 data attribute")
}

#[test]
fn obfuscate_encodes_every_character_and_is_seeded() {
    let address = "alice@example.test";
    let first = render(
        "{{ 'alice@example.test'|obfuscate }}",
        ObfuscateExtension::new().seed(42),
        Autoescape::Off,
    )
    .expect("render");
    let repeat = render(
        "{{ 'alice@example.test'|obfuscate }}",
        ObfuscateExtension::new().seed(42),
        Autoescape::Strategy("html".into()),
    )
    .expect("render");
    let changed = render(
        "{{ 'alice@example.test'|obfuscate }}",
        ObfuscateExtension::new().seed(43),
        Autoescape::Off,
    )
    .expect("render");
    assert_eq!(decode_references(&first), address);
    assert!(!first.contains('@') && !first.contains('.') && !first.contains(':'));
    assert!(!first.contains(address));
    assert_eq!(first, repeat);
    assert_ne!(first, changed);
    let markup_characters = render(
        r#"{{ "<&>\"'"|obfuscate }}"#,
        ObfuscateExtension::new().seed(7),
        Autoescape::Off,
    )
    .expect("render");
    assert_eq!(decode_references(&markup_characters), "<&>\"'");
    assert!(
        markup_characters
            .chars()
            .all(|character| !matches!(character, '<' | '>' | '"' | '\''))
    );
}

#[test]
fn email_link_labels_attributes_and_safety_are_consistent() {
    let template = concat!(
        r#"{{ 'alice@example.test'|obfuscate_email('Hi <Ada>', {'title': '"><script>'}) }}|"#,
        "{{ 'alice@example.test'|obfuscate_email }}|",
        "{{ 'https://example.test/a?x=1&y=2'|obfuscate_link('Visit <site>', {'title': 'A&B'}) }}"
    );
    let output = render(
        template,
        ObfuscateExtension::new(),
        Autoescape::Strategy("html".into()),
    )
    .expect("render");
    let segments: Vec<_> = output.split('|').collect();
    assert_eq!(segments.len(), 3);

    let email = segments[0];
    assert!(email.starts_with("<a href=\""));
    assert!(email.contains("rel=\"nofollow noopener noreferrer\""));
    assert!(email.contains("title=\"&quot;&gt;&lt;script&gt;\""));
    assert!(!email.contains("mailto:") && !email.contains("alice@example.test"));
    assert_eq!(
        decode_references(attribute(email, "href")),
        "mailto:alice@example.test"
    );
    assert_eq!(
        decode_references(
            &email[email.find('>').expect("anchor start") + 1
                ..email.find("</a>").expect("anchor end")]
        ),
        "Hi <Ada>"
    );

    let unlabeled = segments[1];
    let body = &unlabeled[unlabeled.find('>').expect("anchor start") + 1
        ..unlabeled.find("</a>").expect("anchor end")];
    assert_eq!(decode_references(body), "alice@example.test");
    assert!(unlabeled.contains("rel=\"nofollow noopener noreferrer\""));

    let link = segments[2];
    assert!(link.contains("title=\"A&amp;B\""));
    assert!(link.contains("rel=\"nofollow noopener noreferrer\""));
    assert_eq!(
        decode_references(attribute(link, "href")),
        "https://example.test/a?x=1&y=2"
    );
    assert!(!link.contains("https://example.test/a?x=1&y=2"));
    let body =
        &link[link.find('>').expect("anchor start") + 1..link.find("</a>").expect("anchor end")];
    assert_eq!(decode_references(body), "Visit <site>");

    let explicit_rel = render(
        "{{ 'https://example.test'|obfuscate_link(null, {'rel': 'ugc'}) }}",
        ObfuscateExtension::new(),
        Autoescape::Off,
    )
    .expect("render");
    assert!(explicit_rel.contains("rel=\"ugc\""));
    assert!(!explicit_rel.contains("nofollow"));

    let configured_rel = render(
        "{{ 'https://example.test'|obfuscate_link }}",
        ObfuscateExtension::new().rel("external"),
        Autoescape::Off,
    )
    .expect("render");
    assert!(configured_rel.contains("rel=\"external\""));

    let autoescaped = render(
        "{{ 'https://example.test'|obfuscate_link('Example') }}",
        ObfuscateExtension::new(),
        Autoescape::Strategy("html".into()),
    )
    .expect("autoescaped render");
    let unescaped = render(
        "{{ 'https://example.test'|obfuscate_link('Example') }}",
        ObfuscateExtension::new(),
        Autoescape::Off,
    )
    .expect("unescaped render");
    assert_eq!(autoescaped, unescaped);
}

#[test]
fn invalid_inputs_and_rejected_destinations_are_handled() {
    for template in [
        "{{ 'not-an-address'|obfuscate_email }}",
        "{{ 'a@@example.test'|obfuscate_email }}",
        "{{ 'a @example.test'|obfuscate_email }}",
        "{{ 'https://example.test'|obfuscate_link(null, {'bad name': 'x'}) }}",
        "{{ 'https://example.test'|obfuscate_link(null, {'HREF': 'javascript:alert(1)'}) }}",
    ] {
        let error = render(template, ObfuscateExtension::new(), Autoescape::Off)
            .expect_err("invalid call fails");
        assert!(error.to_string().contains("obfuscate_"), "{error}");
    }
    let rejected = render(
        "{{ 'javascript:alert(1)'|obfuscate_link('<unsafe>') }}",
        ObfuscateExtension::new(),
        Autoescape::Off,
    )
    .expect("rejected URL is rendered as text");
    assert_eq!(rejected, "&lt;unsafe&gt;");

    let custom = UrlSchemes::new().allow("matrix").expect("valid scheme");
    let allowed = render(
        "{{ 'matrix:room/id'|obfuscate_link('Open room') }}",
        ObfuscateExtension::new().url_schemes(custom),
        Autoescape::Off,
    )
    .expect("custom scheme allowed");
    assert!(allowed.starts_with("<a href=\""));
    assert_eq!(
        decode_references(attribute(&allowed, "href")),
        "matrix:room/id"
    );

    let default = render(
        "{{ 'matrix:room/id'|obfuscate_link('Open room') }}",
        ObfuscateExtension::new(),
        Autoescape::Off,
    )
    .expect("default policy renders text");
    assert_eq!(default, "Open room");
}

#[test]
fn script_mode_uses_hex_payloads_and_escaped_nonce() {
    let markup = render(
        "{{ 'alice@example.test'|obfuscate_email }}{{ obfuscate_script('nonce<&') }}",
        ObfuscateExtension::new().mode(ObfuscateMode::Script),
        Autoescape::Strategy("html".into()),
    )
    .expect("render");
    let anchor_end = markup.find("</a>").expect("anchor");
    let anchor = &markup[..anchor_end + 4];
    assert!(!anchor.contains("href="));
    assert!(!anchor.contains("alice@example.test"));
    assert!(!anchor.contains("mailto:"));
    assert!(anchor.contains("alice [at] example [dot] test"));
    assert_eq!(
        hex_decode(attribute(anchor, "data-twig-url")),
        "mailto:alice@example.test"
    );
    assert_eq!(
        hex_decode(attribute(anchor, "data-twig-text")),
        "alice@example.test"
    );
    assert!(!markup.contains("alice@example.test"));
    assert!(!markup.contains("mailto:"));
    assert!(markup.contains("nonce=\"nonce&lt;&amp;\""));
    assert!(markup.contains("DOMContentLoaded"));
    assert!(markup.contains("setAttribute('href',destination)"));
    // A payload that does not decode leaves its anchor alone instead of throwing.
    assert!(markup.contains("if(destination===null||!allowed(destination))return;"));
    assert!(markup.contains("catch(error){return null;}"));
    assert!(!markup.contains("eval("));
    assert!(!markup.contains("innerHTML"));
}
