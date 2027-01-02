//! Code in the shape rustfmt 1.88 gives it.

use crate::pattern;

/// `max_width`.
const WIDTH: usize = 100;

/// `fn_call_width`.
const CALL_WIDTH: usize = 60;

/// `chain_width`.
const CHAIN_WIDTH: usize = 60;

/// The chain that turns an iterator into a list of strings.
pub const INTO_STRINGS: &str = ".into_iter().map(|s| s.into()).collect::<Vec<String>>()";

/// A call to `replace` that fills in a part of a path.
#[derive(Debug, Clone, Copy)]
pub struct Replacement<'a> {
    key: &'a str,
    value: &'a str,
}

impl<'a> Replacement<'a> {
    /// Reads `.replace("key", value)`.
    pub fn parse(call: &'a str) -> Option<Self> {
        let (key, value) = call.strip_prefix(".replace(\"")?.strip_suffix(')')?.split_once("\", ")?;
        Some(Self { key, value })
    }

    fn arguments(self) -> String {
        format!("\"{}\", {}", self.key, self.value)
    }

    fn fits(self) -> bool {
        self.arguments().len() <= CALL_WIDTH
    }

    /// The arguments with a line for each.
    fn lines(self, indent: usize) -> String {
        let padding = pad(indent);
        format!("{padding}\"{}\",\n{padding}{},\n", self.key, expression(indent, self.value))
    }

    fn link(self, indent: usize, terminator: &str) -> String {
        let padding = pad(indent);
        let line = format!("{padding}.replace({}){terminator}", self.arguments());
        if self.fits() && line.len() <= WIDTH {
            return line;
        }
        format!("{padding}.replace(\n{}{padding}){terminator}", self.lines(indent + 4))
    }
}

/// The signature of a function.
pub fn function(indent: usize, prefix: &str, parameters: &[String], result: &str) -> String {
    let padding = pad(indent);
    let suffix = if result.is_empty() { " {".to_owned() } else { format!(" -> {result} {{") };
    let line = format!("{padding}{prefix}({}){suffix}", parameters.join(", "));
    if line.len() <= WIDTH {
        return line;
    }
    format!("{padding}{prefix}(\n{}{padding}){suffix}", lines(indent + 4, parameters))
}

/// A call as a statement.
pub fn call(indent: usize, callee: &str, arguments: &[String], terminator: &str) -> String {
    let padding = pad(indent);
    let joined = arguments.join(", ");
    let line = format!("{padding}{callee}({joined}){terminator}");
    if joined.len() <= CALL_WIDTH && line.len() <= WIDTH {
        return line;
    }
    let arguments: Vec<String> = arguments.iter().map(|argument| json(indent + 4, argument)).collect();
    format!("{padding}{callee}(\n{}{padding}){terminator}", lines(indent + 4, &arguments))
}

/// A request of the client.
pub fn request(indent: usize, method: &str, arguments: &[String]) -> String {
    let inner = pad(indent + 4);
    let joined = arguments.join(", ");
    let mut link = format!("{inner}.{method}({joined})");
    if joined.len() > CALL_WIDTH || link.len() > WIDTH {
        link = format!("{inner}.{method}(\n{}{inner})", lines(indent + 8, arguments));
    }
    format!("{}self.client\n{link}\n{inner}.await", pad(indent))
}

/// The variable that holds the path of a request.
pub fn path(indent: usize, path: &str, replacements: &[Replacement<'_>]) -> String {
    let padding = pad(indent);
    let literal = format!("\"{path}\"");
    let links: String =
        replacements.iter().map(|replacement| format!(".replace({})", replacement.arguments())).collect();
    let chain = format!("{literal}.to_string(){links}");
    let line = format!("{padding}let path = {chain};");
    let fits = replacements.iter().all(|replacement| replacement.fits());
    if replacements.is_empty() || (fits && chain.len() <= CHAIN_WIDTH && line.len() <= WIDTH) {
        return line;
    }

    if let [replacement] = replacements
        && !replacement.fits()
    {
        let chain = format!("{literal}.to_string().replace(");
        let line = format!("{padding}let path = {chain}");
        if chain.len() <= CHAIN_WIDTH && line.len() <= WIDTH {
            return format!("{line}\n{}{padding});", replacement.lines(indent + 4));
        }
    }

    let mut first = format!("{padding}let path = {literal}");
    let mut inner = indent + 4;
    if first.len() > WIDTH {
        first = format!("{padding}let path =\n{}{literal}", pad(inner));
        inner += 4;
    }
    let links: Vec<String> = replacements
        .iter()
        .enumerate()
        .map(|(index, replacement)| replacement.link(inner, if index + 1 == replacements.len() { ";" } else { "" }))
        .collect();
    format!("{first}\n{}.to_string()\n{}", pad(inner), links.join("\n"))
}

/// An arm of a match that gives a string.
pub fn arm(indent: usize, pattern: &str, value: &str) -> String {
    let padding = pad(indent);
    let line = format!("{padding}{pattern} => \"{value}\",");
    if line.len() <= WIDTH {
        return line;
    }
    format!("{padding}{pattern} => {{\n{padding}    \"{value}\"\n{padding}}}")
}

/// An assignment.
pub fn assignment(indent: usize, name: &str, value: &str, terminator: &str) -> String {
    let padding = pad(indent);
    let line = format!("{padding}{name} = {value}{terminator}");
    if line.len() <= WIDTH {
        return line;
    }
    format!("{padding}{name} =\n{padding}    {value}{terminator}")
}

/// A chain of one call.
pub fn chain(indent: usize, receiver: &str, call: &str) -> String {
    let padding = pad(indent);
    let chain = format!("{receiver}{call}");
    if chain.len() <= CHAIN_WIDTH && indent + chain.len() <= WIDTH {
        return format!("{padding}{chain}");
    }
    format!("{padding}{receiver}\n{padding}    {call}")
}

/// The statement that sets a header of the client.
pub fn header(indent: usize, key: &str, value: String) -> String {
    let padding = pad(indent);
    let arguments = [format!("\"{key}\""), value];
    let joined = arguments.join(", ");
    let insert = format!("{padding}    .insert({joined});");
    if joined.len() <= CALL_WIDTH && insert.len() <= WIDTH {
        return format!("{padding}next.config\n{padding}    .headers\n{insert}");
    }
    call(indent, "next.config.headers.insert", &arguments, ";")
}

fn pad(indent: usize) -> String {
    " ".repeat(indent)
}

fn lines(indent: usize, items: &[String]) -> String {
    let padding = pad(indent);
    items.iter().map(|item| format!("{padding}{item},\n")).collect()
}

/// An argument, with the chain inside `json!` broken when it is too wide.
fn json(indent: usize, argument: &str) -> String {
    let inner = argument.strip_prefix("json!(").and_then(|argument| argument.strip_suffix(')'));
    let Some((inner, receiver)) = inner.and_then(|inner| Some((inner, inner.strip_suffix(INTO_STRINGS)?))) else {
        return argument.to_owned();
    };
    if inner.len() <= CHAIN_WIDTH {
        return argument.to_owned();
    }
    let padding = pad(indent + 4);
    format!("json!({receiver}\n{padding}.into_iter()\n{padding}.map(|s| s.into())\n{padding}.collect::<Vec<String>>())")
}

/// An expression, broken when it is too wide.
fn expression(indent: usize, value: &str) -> String {
    if value.len() <= CHAIN_WIDTH {
        return value.to_owned();
    }

    // rustfmt puts an argument that is too long on a line of its own inside the
    // call, with a trailing comma.
    if let Some((callee, argument)) = only_argument(value) {
        let inner = indent + 4;
        return format!("{callee}\n{}{},\n{})", pad(inner), expression(inner, argument), pad(indent));
    }

    let separator = format!("\n{}.", pad(indent + 4));
    let mut broken = String::with_capacity(value.len());
    for (index, character) in value.char_indices() {
        let next = value[index + character.len_utf8()..].chars().next();
        if character == '.' && index > 0 && next.is_some_and(|next| next.is_ascii_alphabetic() || next == '_') {
            broken.push_str(&separator);
        } else {
            broken.push(character);
        }
    }
    broken
}

/// The start of a call to a plain path, its parenthesis included, and the
/// argument, when the expression is such a call with one argument.
fn only_argument(value: &str) -> Option<(&str, &str)> {
    let [callee] = pattern::captures(r"/^(&?[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\()/", value)?;
    let argument = value.get(callee.len()..)?.strip_suffix(')')?;

    let mut depth = 0_usize;
    let mut quoted = false;
    let mut characters = argument.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' if quoted => {
                characters.next();
            }
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            ',' if depth == 0 => return None,
            _ => {}
        }
    }
    (depth == 0 && !quoted).then_some((&value[..callee.len()], argument))
}
