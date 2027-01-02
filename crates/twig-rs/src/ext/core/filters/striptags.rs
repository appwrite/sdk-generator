use super::super::util::{s, text};
use crate::error::ErrorKind;
use crate::runtime::{Natives, Params};
use crate::value::Value;

/// `strip_tags()`: a port of PHP's `php_strip_tags_ex` state machine (HTML tags with quoted
/// attributes, nesting depth, `<!...>`, `<!-- -->` comments and `<?...?>` blocks).
pub(super) fn register(n: &mut Natives) {
    n.filter(
        "striptags",
        Params::new()
            .req("value")
            .opt("allowable_tags", Value::Null),
        |c, a| {
            let t = text(c, &a[0])?;
            let allowed = match &a[1] {
                Value::Null => String::new(),
                Value::Array(arr) => {
                    let mut allowed = String::new();
                    for value in arr.values() {
                        let tag = match text(c, value) {
                            Ok(tag) => tag,
                            Err(e) if e.kind() == ErrorKind::Security => return Err(e),
                            Err(_) => String::new(),
                        };
                        allowed.push('<');
                        allowed.push_str(&tag.to_lowercase());
                        allowed.push('>');
                    }
                    allowed
                }
                other => text(c, other)?.to_lowercase(),
            };
            Ok(s(strip_tags(&t, &allowed)))
        },
    );
}

/// `<name>` form of a collected tag, as `php_tag_find` normalises it.
fn normalized(tag: &str) -> String {
    let body = tag.trim_start_matches('<').trim_start_matches('/');
    let name: String = body
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>')
        .collect();
    format!("<{}>", name.to_lowercase())
}

pub(crate) fn strip_tags(input: &str, allowed: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let allow = !allowed.is_empty();
    let mut out = String::new();
    let mut tag = String::new();
    // 0 text, 1 html tag, 2 `<? ?>`, 3 `<! >`, 4 comment.
    let (mut state, mut depth, mut br) = (0u8, 0usize, 0i32);
    let (mut in_q, mut lc) = ('\0', '\0');
    for (i, &c) in chars.iter().enumerate() {
        let prev = |n: usize| if i >= n { chars[i - n] } else { '\0' };
        let mut plain = false;
        match c {
            '\0' => {}
            '<' => {
                if in_q != '\0' {
                    continue;
                }
                if chars.get(i + 1).is_some_and(|n| n.is_whitespace()) {
                    plain = true;
                } else if state == 0 {
                    lc = '<';
                    state = 1;
                    tag.clear();
                    tag.push('<');
                } else if state == 1 {
                    depth += 1;
                }
            }
            '(' if state == 2 => {
                if lc != '"' && lc != '\'' {
                    lc = '(';
                    br += 1;
                }
            }
            ')' if state == 2 => {
                if lc != '"' && lc != '\'' {
                    lc = ')';
                    br -= 1;
                }
            }
            '>' => {
                if depth > 0 {
                    depth -= 1;
                    continue;
                }
                if in_q != '\0' {
                    continue;
                }
                match state {
                    1 => {
                        if lc != '"' && lc != '\'' {
                            lc = '>';
                            in_q = '\0';
                            state = 0;
                            if allow {
                                tag.push('>');
                                if allowed.contains(&normalized(&tag)) {
                                    out.push_str(&tag);
                                }
                                tag.clear();
                            }
                        } else if allow {
                            tag.push('>');
                        }
                    }
                    2 => {
                        if br == 0 && lc != '"' && prev(1) == '?' {
                            in_q = '\0';
                            state = 0;
                        }
                    }
                    3 => {
                        in_q = '\0';
                        state = 0;
                    }
                    4 => {
                        if prev(1) == '-' && prev(2) == '-' {
                            in_q = '\0';
                            state = 0;
                        }
                    }
                    _ => out.push('>'),
                }
            }
            '"' | '\'' => {
                if state == 4 {
                    continue;
                }
                if state == 2 && prev(1) != '\\' {
                    if lc == c {
                        lc = '\0';
                    } else if lc != '\\' {
                        lc = c;
                    }
                } else if state == 0 {
                    out.push(c);
                } else if allow && state == 1 {
                    tag.push(c);
                }
                if state != 0
                    && i > 0
                    && (state == 1 || prev(1) != '\\')
                    && (in_q == '\0' || c == in_q)
                {
                    in_q = if in_q != '\0' { '\0' } else { c };
                }
            }
            '!' if state == 1 && prev(1) == '<' => {
                state = 3;
                lc = c;
            }
            '-' if state == 3 && i >= 2 && prev(1) == '-' && prev(2) == '!' => state = 4,
            '?' if state == 1 && prev(1) == '<' => {
                br = 0;
                state = 2;
            }
            _ => plain = true,
        }
        if plain {
            if state == 0 {
                out.push(c);
            } else if allow && state == 1 {
                tag.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::strip_tags;

    #[test]
    fn follows_php_strip_tags() {
        assert_eq!(strip_tags("<b>bold</b> text", ""), "bold text");
        assert_eq!(strip_tags("<b>bold</b><i>x</i>", "<b>"), "<b>bold</b>x");
        assert_eq!(strip_tags("a < b > c", ""), "a < b > c");
        assert_eq!(strip_tags("<<b>>", ""), "");
        assert_eq!(strip_tags("<<b>>", "<b><i>"), "<b>");
        assert_eq!(strip_tags("<a title='>'>q</a>", ""), "q");
        assert_eq!(
            strip_tags("<!-- c -->x<?php echo 1; ?>y<!DOCTYPE html>z", ""),
            "xyz"
        );
        assert_eq!(strip_tags("a<b", ""), "a");
        assert_eq!(strip_tags("1 > 0", ""), "1 > 0");
        assert_eq!(strip_tags("a<?php echo (1) . ')' ; ?>b", ""), "ab");
        assert_eq!(strip_tags("a<?php echo \"?>\"; ?>b", ""), "ab");
        assert_eq!(
            strip_tags("<a href=\"x>y\">t</a>", "<a>"),
            "<a href=\"xy\">t</a>"
        );
        assert_eq!(strip_tags("x<!-- a > b -->y", ""), "xy");
        assert_eq!(
            strip_tags("<P class='c'>p</P><br/>", "<p><br>"),
            "<P class='c'>p</P><br/>"
        );
        assert_eq!(strip_tags("a\0b", ""), "ab");
        assert_eq!(strip_tags("<b>x</b>", ""), "x");
    }
}
