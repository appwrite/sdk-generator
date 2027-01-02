use super::super::util::{s, text};
use crate::runtime::{Natives, Params};
use crate::value::Value;

/// `mb_convert_case(MB_CASE_TITLE)` with PHP 8.3 word rules: a word is a run of cased and
/// case-ignorable characters; its first cased letter is title-cased, the rest lower-cased.
pub(super) fn register(n: &mut Natives) {
    n.filter("title", Params::new().req("value"), |c, a| {
        if matches!(a[0], Value::Array(_)) {
            return Err(c.error(
                "An exception has been thrown during the rendering of a template (\"mb_convert_case(): Argument #1 ($string) must be of type string, array given\").",
            ));
        }
        Ok(s(title_case(&text(c, &a[0])?)))
    });
}

fn is_titlecase_letter(ch: char) -> bool {
    matches!(ch, '\u{01C5}' | '\u{01C8}' | '\u{01CB}' | '\u{01F2}' | '\u{1F88}'..='\u{1F8F}' | '\u{1F98}'..='\u{1F9F}' | '\u{1FA8}'..='\u{1FAF}' | '\u{1FBC}' | '\u{1FCC}' | '\u{1FFC}')
}

fn is_cased(ch: char) -> bool {
    ch.is_lowercase() || ch.is_uppercase() || is_titlecase_letter(ch)
}

/// Unicode `Case_Ignorable`, as far as the common scripts need.
fn is_case_ignorable(ch: char) -> bool {
    matches!(ch,
        '\'' | '.' | ':' | '^' | '`' | '\u{00A8}' | '\u{00AD}' | '\u{00AF}' | '\u{00B4}' | '\u{00B7}' | '\u{00B8}'
        | '\u{0300}'..='\u{036F}' | '\u{0387}' | '\u{0483}'..='\u{0489}' | '\u{055F}' | '\u{0591}'..='\u{05BD}'
        | '\u{05F4}' | '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{02B0}'..='\u{02FF}'
        | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{200B}'..='\u{200F}' | '\u{2018}' | '\u{2019}'
        | '\u{2024}' | '\u{2027}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{20D0}'..='\u{20FF}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{FE13}' | '\u{FE20}'..='\u{FE2F}' | '\u{FE52}' | '\u{FE55}' | '\u{FEFF}'
        | '\u{FF07}' | '\u{FF0E}' | '\u{FF1A}')
}

fn push_title(out: &mut String, ch: char) {
    match ch {
        '\u{01C4}'..='\u{01C6}' => out.push('\u{01C5}'),
        '\u{01C7}'..='\u{01C9}' => out.push('\u{01C8}'),
        '\u{01CA}'..='\u{01CC}' => out.push('\u{01CB}'),
        '\u{01F1}'..='\u{01F3}' => out.push('\u{01F2}'),
        '\u{00DF}' => out.push_str("Ss"),
        '\u{FB00}' => out.push_str("Ff"),
        '\u{FB01}' => out.push_str("Fi"),
        '\u{FB02}' => out.push_str("Fl"),
        '\u{FB03}' => out.push_str("Ffi"),
        '\u{FB04}' => out.push_str("Ffl"),
        '\u{FB05}' | '\u{FB06}' => out.push_str("St"),
        '\u{0587}' => out.push_str("\u{0535}\u{0582}"),
        c => out.extend(c.to_uppercase()),
    }
}

fn title_case(t: &str) -> String {
    let chars: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len());
    let mut in_word = false;
    for (i, &ch) in chars.iter().enumerate() {
        if in_word {
            if is_case_ignorable(ch) {
                out.push(ch);
            } else if is_cased(ch) {
                if ch == '\u{03A3}' {
                    out.push(sigma(&chars, i));
                } else {
                    out.extend(ch.to_lowercase());
                }
            } else {
                in_word = false;
                out.push(ch);
            }
        } else if is_cased(ch) {
            in_word = true;
            push_title(&mut out, ch);
        } else {
            out.push(ch);
        }
    }
    out
}

/// Lower-case sigma: final (`ς`) after a cased letter and before no cased letter.
fn sigma(chars: &[char], i: usize) -> char {
    let before = chars[..i].iter().rev().find(|c| !is_case_ignorable(**c));
    let after = chars[i + 1..].iter().find(|c| !is_case_ignorable(**c));
    if before.is_some_and(|c| is_cased(*c)) && !after.is_some_and(|c| is_cased(*c)) {
        '\u{03C2}'
    } else {
        '\u{03C3}'
    }
}

#[cfg(test)]
mod tests {
    use super::title_case;

    #[test]
    fn follows_the_php_word_rules() {
        assert_eq!(title_case("hELLO wORLD"), "Hello World");
        assert_eq!(title_case("a1b c2d"), "A1B C2D");
        assert_eq!(title_case("o'neil mc-donald"), "O'neil Mc-Donald");
        assert_eq!(title_case("ß ﬁne ǆ"), "Ss Fine ǅ");
        assert_eq!(title_case("ΑΣ ΟΔΟΣ"), "Ας Οδος");
        assert_eq!(
            title_case("i\u{307}stanbul \u{130}STANBUL"),
            "I\u{307}stanbul \u{130}stanbul"
        );
        assert_eq!(title_case("日本語 text"), "日本語 Text");
        assert_eq!(
            title_case("ﬀ ﬃ ﬅ և ǉ ǌ ǳ"),
            "Ff Ffi St \u{0535}\u{0582} ǈ ǋ ǲ"
        );
        assert_eq!(title_case("σ ΑΣΣ"), "Σ Ασσ".replace("Ασσ", "Ασς"));
        assert_eq!(title_case("a\u{2019}b."), "A\u{2019}b.");
    }
}
