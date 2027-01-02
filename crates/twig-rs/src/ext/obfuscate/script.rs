use super::{ObfuscateExtension, push_html_attribute};

/// The `<script>` element of `obfuscate_script`.
///
/// `decode` answers `null` for a payload that is not an even number of hexadecimal digits or not
/// UTF-8; such an anchor (only hand-edited markup has one) is left alone instead of throwing, which
/// would keep every later anchor from being restored. `bench/wasm-runtimes/obfuscate.mjs` runs the
/// script in Chromium, Firefox, WebKit and Ladybird.
pub(super) fn script(extension: &ObfuscateExtension, nonce: Option<&str>) -> String {
    let schemes = extension.url_schemes.allowed_schemes();
    let mut output = String::with_capacity(800 + schemes.len().saturating_mul(16));
    output.push_str("<script");
    if let Some(nonce) = nonce {
        output.push_str(" nonce=\"");
        push_html_attribute(nonce, &mut output);
        output.push('"');
    }
    output.push_str(">(function(){const schemes=[");
    for (index, scheme) in schemes.iter().enumerate() {
        if index != 0 {
            output.push(',');
        }
        output.push('\'');
        output.push_str(scheme);
        output.push('\'');
    }
    output.push_str("];const any=");
    output.push_str(if extension.url_schemes.allows_any() {
        "true"
    } else {
        "false"
    });
    output.push_str(";const relative=");
    output.push_str(if extension.url_schemes.allows_relative() {
        "true"
    } else {
        "false"
    });
    output.push_str(
        ";function decode(value){if(value.length%2||/[^0-9a-f]/i.test(value))return null;try{return decodeURIComponent(value.replace(/../g,'%$&'));}catch(error){return null;}}function allowed(url){if(any)return true;url=url.replace(/^[\\s\\u0000-\\u001f\\u007f-\\u009f]+/,'');const head=url.split(/[/?#]/,1)[0],colon=head.indexOf(':');return colon<0?relative:schemes.indexOf(head.slice(0,colon).toLowerCase())>=0;}function restore(){document.querySelectorAll('[data-twig-url]').forEach(function(anchor){const destination=decode(anchor.getAttribute('data-twig-url')||'');if(destination===null||!allowed(destination))return;anchor.setAttribute('href',destination);const text=anchor.getAttribute('data-twig-text'),label=text===null?null:decode(text);if(label!==null)anchor.textContent=label;});}if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',restore,{once:true});else restore();})();</script>",
    );
    output
}
