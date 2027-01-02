//! Code in the shape Black gives it.

use crate::filters::WHITESPACE;

/// The line length of Black, as `templates/python/pyproject.toml.twig` sets it.
const WIDTH: usize = 120;

/// A condition of clauses joined by `and`, with a line for each when it is too
/// wide for one.
pub fn condition(clauses: &[String], level: usize) -> String {
    let padding = " ".repeat(level);
    let line = format!("{padding}if {}:", clauses.join(" and "));
    if line.len() <= WIDTH {
        return line;
    }
    let separator = format!("\n{padding}    and ");
    format!("{padding}if (\n{padding}    {}\n{padding}):", clauses.join(&separator))
}

/// A statement that ends with a call, with a line for each argument when its
/// last line is too wide.
pub fn call(statement: &str) -> String {
    let start = statement.rfind('\n').map_or(0, |index| index + 1);
    let line = statement[start..].trim_end_matches(WHITESPACE);
    let Some(open) = opening(line).filter(|_| line.len() > WIDTH) else { return statement.to_owned() };
    let arguments = &line[open + 1..line.len() - 1];
    if arguments.trim_matches(WHITESPACE).is_empty() {
        return statement.to_owned();
    }

    let padding = " ".repeat(line.len() - line.trim_start_matches(WHITESPACE).len());
    let arguments: String = split(arguments).iter().map(|argument| format!("{padding}    {argument},\n")).collect();
    format!("{}{}\n{arguments}{padding})", &statement[..start], &line[..=open])
}

/// Prose in a docstring, which is a string: a backslash would start an escape
/// and three quotes would end it. The third quote becomes `\x22`, which reads
/// the same when Twig escapes it for HTML.
pub fn docstring(description: &str, level: usize) -> String {
    let mut escaped = String::with_capacity(description.len());
    let mut quotes = 0;
    for character in description.trim_matches(WHITESPACE).chars() {
        match character {
            '"' if quotes == 2 => escaped.push_str(r"\x22"),
            '\\' => escaped.push_str(r"\\"),
            _ => escaped.push(character),
        }
        quotes = if character == '"' && quotes < 2 { quotes + 1 } else { 0 };
    }

    let padding = " ".repeat(level);
    let lines: Vec<String> = escaped
        .replace("\r\n", "\n")
        .split('\n')
        .map(|line| line.trim_end_matches(WHITESPACE))
        .enumerate()
        .map(|(index, line)| if index > 0 && !line.is_empty() { format!("{padding}{line}") } else { line.to_owned() })
        .collect();
    lines.join("\n")
}

/// The type of a field, with a line for every member of a union.
pub fn field_type(name: &str) -> String {
    let Some((prefix, rest)) = name.split_once("Union[") else { return name.to_owned() };
    let mut depth = 1;
    let end = rest.find(|character| {
        match character {
            '[' => depth += 1,
            ']' => depth -= 1,
            _ => {}
        }
        depth == 0
    });
    let Some(end) = end else { return name.to_owned() };
    let outer = prefix.matches('[').count().saturating_sub(prefix.matches(']').count());
    if rest[end + 1..] != "]".repeat(outer) {
        return name.to_owned();
    }

    let padding = " ".repeat(4 + outer * 4);
    let mut lines = vec![if prefix.is_empty() { "Union[".to_owned() } else { format!("{prefix}\n{padding}Union[") }];
    lines.extend(split(&rest[..end]).iter().map(|member| format!("{padding}    {member},")));
    lines.extend((0..=outer).rev().map(|level| format!("{}]", " ".repeat(4 + level * 4))));
    lines.join("\n")
}

/// Where the parenthesis opens that the last character of a line closes.
fn opening(line: &str) -> Option<usize> {
    let quoted = quoted(line);
    if !line.ends_with(')') || quoted.last() == Some(&true) {
        return None;
    }
    let mut depth = 0;
    line.bytes().enumerate().rev().filter(|(index, _)| !quoted[*index]).find_map(|(index, byte)| {
        match byte {
            b')' => depth += 1,
            b'(' => depth -= 1,
            _ => return None,
        }
        (depth == 0).then_some(index)
    })
}

/// Arguments without the commas between them.
fn split(arguments: &str) -> Vec<&str> {
    let quoted = quoted(arguments);
    let mut found = Vec::new();
    let (mut start, mut depth) = (0, 0);
    for (index, byte) in arguments.bytes().enumerate().filter(|(index, _)| !quoted[*index]) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b',' if depth == 0 => {
                found.push(arguments[start..index].trim_matches(WHITESPACE));
                start = index + 1;
            }
            _ => {}
        }
    }
    let last = arguments[start..].trim_matches(WHITESPACE);
    if !last.is_empty() {
        found.push(last);
    }
    found
}

/// Whether each byte of a line is in a string, where a parenthesis or comma is
/// only text.
fn quoted(line: &str) -> Vec<bool> {
    let mut quote = None;
    let mut previous = 0;
    line.bytes()
        .map(|byte| {
            let inside = quote.is_some() || matches!(byte, b'\'' | b'"');
            match quote {
                Some(open) if byte == open && previous != b'\\' => quote = None,
                None if inside => quote = Some(byte),
                _ => {}
            }
            previous = byte;
            inside
        })
        .collect()
}
