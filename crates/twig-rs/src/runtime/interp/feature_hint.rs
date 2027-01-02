//! Names optional extensions behind callables whose native implementation is missing.

/// `(kind, name, feature, enabled)`: callables gated by a built-in Cargo feature.
const GATED: [(&str, &str, &str, bool); 3] = [
    ("filter", "date", "date", cfg!(feature = "date")),
    ("filter", "date_modify", "date", cfg!(feature = "date")),
    ("function", "date", "date", cfg!(feature = "date")),
];

/// The `NotImplemented` message for a callable without a native.
pub(super) fn missing_native(kind: &str, name: &str) -> String {
    for (k, n, feature, enabled) in GATED {
        if !enabled && k == kind && n == name {
            return format!(
                "{kind} \"{name}\" requires the \"{feature}\" Cargo feature of twig-rs"
            );
        }
    }
    if kind == "filter" && name == "convert_encoding" {
        return "filter \"convert_encoding\" requires the twig-encoding crate (EncodingExtension)"
            .to_owned();
    }
    format!("{kind} {name}")
}

#[cfg(test)]
mod tests {
    use super::missing_native;

    #[test]
    fn ungated_callables_keep_the_plain_message() {
        assert_eq!(missing_native("filter", "nope"), "filter nope");
        assert_eq!(
            missing_native("function", "convert_encoding"),
            "function convert_encoding"
        );
    }

    #[cfg(not(feature = "date"))]
    #[test]
    fn date_callables_name_the_date_feature() {
        let want = |kind: &str, name: &str| {
            format!("{kind} \"{name}\" requires the \"date\" Cargo feature of twig-rs")
        };
        assert_eq!(missing_native("filter", "date"), want("filter", "date"));
        assert_eq!(
            missing_native("filter", "date_modify"),
            want("filter", "date_modify")
        );
        assert_eq!(missing_native("function", "date"), want("function", "date"));
    }

    #[test]
    fn convert_encoding_names_its_extension() {
        assert_eq!(
            missing_native("filter", "convert_encoding"),
            "filter \"convert_encoding\" requires the twig-encoding crate (EncodingExtension)"
        );
    }

    #[cfg(feature = "date")]
    #[test]
    fn enabled_features_give_no_hint() {
        assert_eq!(missing_native("filter", "date"), "filter date");
    }
}
