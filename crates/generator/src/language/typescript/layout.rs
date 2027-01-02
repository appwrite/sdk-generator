//! Code broken over lines as Prettier prints it. Where a line breaks depends on
//! its width, which a template cannot measure.

use crate::pattern::captures;

/// The print width of Prettier.
pub const WIDTH: usize = 80;

/// The widest lone argument that Prettier keeps beside its callee, moving the
/// call to the next line instead. Fitted to what Prettier prints.
const HUGGABLE: usize = 20;

/// A call of the setup of a client in an example.
#[derive(Debug)]
pub struct Call {
    /// The name of the method.
    pub method: String,
    /// What it takes.
    pub argument: String,
    /// What the example says about it.
    pub comment: String,
}

/// The number of characters.
pub fn width(text: &str) -> usize {
    text.chars().count()
}

/// The spaces a line starts with.
pub fn indent(level: usize) -> String {
    " ".repeat(level)
}

/// `trim()`.
pub fn trim(text: &str) -> &str {
    text.trim_matches([' ', '\n', '\r', '\t', '\u{b}', '\0'])
}

/// The parts between the delimiters that are not in quotes or brackets, nor,
/// with `generics`, between `<` and `>`.
pub fn split(text: &str, delimiter: char, generics: bool) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0_i32;
    let mut quote = None;
    let mut escaped = false;
    let mut previous = None;

    for character in text.chars() {
        let before = previous.replace(character);
        if let Some(open) = quote {
            current.push(character);
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == open {
                quote = None;
            }
            continue;
        }

        match character {
            '\'' | '"' => quote = Some(character),
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => depth -= 1,
            '<' if generics => depth += 1,
            // `=>` is an arrow.
            '>' if generics && before != Some('=') => depth -= 1,
            _ => {}
        }

        if character == delimiter && depth == 0 {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(character);
        }
    }
    parts.push(current);
    parts.iter().map(|part| trim(part)).filter(|part| !part.is_empty()).map(str::to_owned).collect()
}

/// An `if`.
pub fn guard(operands: &[String], level: usize, operator: &str) -> String {
    let line = format!("if ({}) {{", operands.join(&format!(" {operator} ")));
    if level + width(&line) <= WIDTH {
        return line;
    }
    let pad = indent(level);
    let inner = indent(level + 4);
    format!("if (\n{inner}{}\n{pad}) {{", operands.join(&format!(" {operator}\n{inner}")))
}

/// The setup of a client. One call stays on the line of the constructor.
pub fn client(calls: &[Call], constructor: &str) -> String {
    let comment = |call: &Call| {
        if call.comment.is_empty() { String::new() } else { format!(" // {}", call.comment) }
    };
    match calls {
        [] => format!("const client = {constructor};"),
        [call] => {
            let line = format!("const client = {constructor}.{}('{}');", call.method, call.argument);
            if width(&line) <= WIDTH {
                return line + &comment(call);
            }
            format!("const client = {constructor}.{}(\n    '{}',\n);{}", call.method, call.argument, comment(call))
        }
        [calls @ .., last] => {
            let line =
                |call: &Call, end: &str| format!("\n    .{}('{}'){end}{}", call.method, call.argument, comment(call));
            let lines: String = calls.iter().map(|call| line(call, "")).collect();
            format!("const client = {constructor}{lines}{}", line(last, ";"))
        }
    }
}

/// A call with a list of arguments. `prefix` is the width of what the line
/// holds before it, without the space between the two.
pub fn arguments(callee: &str, arguments: &[String], level: usize, suffix: &str, prefix: usize) -> String {
    let call = format!("{callee}({}){suffix}", arguments.join(", "));
    let lead = if prefix > 0 { " " } else { "" };
    if arguments.is_empty() || level + prefix + width(&call) <= WIDTH {
        return format!("{lead}{call}");
    }

    let pad = indent(level);
    let inner = indent(level + 4);
    if let [argument] = arguments
        && prefix > 0
        && width(argument) <= HUGGABLE
    {
        if level + 4 + width(&call) <= WIDTH {
            return format!("\n{inner}{call}");
        }
        return format!("\n{inner}{callee}(\n{}{argument},\n{inner}){suffix}", indent(level + 8));
    }

    let lines: String = arguments.iter().map(|argument| format!("{inner}{argument},\n")).collect();
    format!("{lead}{callee}(\n{lines}{pad}){suffix}")
}

/// An assignment.
pub fn assignment(left: &str, right: &str, level: usize) -> String {
    if level + width(left) + width(right) + 4 <= WIDTH {
        format!("{left} = {right};")
    } else {
        format!("{left} =\n{}{right};", indent(level + 4))
    }
}

/// A member of the object that an example passes.
pub fn entry(key: &str, value: &str, comment: &str, level: usize) -> String {
    let line = format!("{key}: {value},{comment}");
    if level + width(key) + width(value) + 3 <= WIDTH || value.contains('\n') {
        return line;
    }

    if let Some(items) = between(value, "[", "]") {
        let items: String = split(items, ',', false).iter().map(|item| format!("        {item},\n")).collect();
        return format!("{key}: [\n{items}    ],{comment}");
    }

    let pad = indent(level);
    if let Some(members) = between(value, "{ ", " }") {
        let members = split(members, ',', false);
        if members.len() > 1 {
            let members: String = members.iter().map(|member| format!("{pad}    {member},\n")).collect();
            return format!("{key}: {{\n{members}{pad}}},{comment}");
        }
    }

    // A key no wider than an indent gains nothing from a line of its own.
    if width(key) <= 6 { line } else { format!("{key}:\n{pad}    {value},{comment}") }
}

fn between<'a>(value: &'a str, start: &str, end: &str) -> Option<&'a str> {
    (value.starts_with(start) && value.ends_with(end))
        .then(|| value.get(start.len()..value.len().saturating_sub(end.len())).unwrap_or_default())
}

/// A named import.
pub fn import(names: &[String], module: &str) -> String {
    let line = format!("import {{ {} }} from '{module}';", names.join(", "));
    if width(&line) <= WIDTH {
        return line;
    }
    let names: String = names.iter().map(|name| format!("    {name},\n")).collect();
    format!("import {{\n{names}}} from '{module}';")
}

/// The condition that tells an object of parameters from the first of a list
/// of arguments. It is always wider than a line.
pub fn overload(required: bool, keys: &[String], rest: bool) -> String {
    let outer = indent(12);
    let inner = if required { indent(12) } else { indent(16) };

    let mut operands = vec![
        "paramsOrFirst".to_owned(),
        "typeof paramsOrFirst === 'object'".to_owned(),
        "!Array.isArray(paramsOrFirst)".to_owned(),
    ];
    match keys {
        [] => {}
        [key] => operands.push(key.clone()),
        keys => {
            let group = format!("({})", keys.join(" || "));
            operands.push(if width(&inner) + width(&group) <= WIDTH {
                group
            } else {
                format!("({})", keys.join(&format!(" ||\n{inner}    ")))
            });
        }
    }

    let condition = operands.join(&format!(" &&\n{inner}"));
    if required {
        return condition;
    }
    // Arguments after an omitted first one are a list of arguments.
    let omitted = if rest {
        "(typeof paramsOrFirst === 'undefined' && rest.length === 0)"
    } else {
        "typeof paramsOrFirst === 'undefined'"
    };
    format!("{omitted} ||\n{outer}({condition})")
}

/// An optional element of a tuple. Without parentheses, the `?` would belong
/// to the last member of a union, and be invalid after other types.
pub fn element(kind: &str) -> String {
    if kind.contains(" extends ") || kind.contains("=>") || split(kind, '|', true).len() > 1 {
        format!("({kind})?")
    } else {
        format!("{kind}?")
    }
}

/// An exported type.
pub fn alias(name: &str, generics: &str, tail: &str, level: usize) -> String {
    let line = format!("export type {name}{generics} = {tail}");
    if generics.is_empty() || level + width(&line) <= WIDTH {
        return line;
    }
    format!("export type {name}{} = {tail}", broken_generics(generics, level))
}

/// Generic parameters, one per line.
fn broken_generics(generics: &str, level: usize) -> String {
    let inner = indent(level + 4);
    let parameters = generics.strip_prefix('<').unwrap_or(generics);
    let parameters = parameters.strip_suffix('>').unwrap_or(parameters);
    let parameters: String =
        split(parameters, ',', true).iter().map(|parameter| format!("{inner}{parameter},\n")).collect();
    format!("<\n{parameters}{}>", indent(level))
}

/// The path of a request, with a `.replace()` for every parameter.
pub fn path(path: &str, replacements: &[[String; 2]], level: usize) -> String {
    let literal = format!("'{path}'");
    let call = |[search, value]: &[String; 2]| format!(".replace('{search}', {value})");
    let broken = |[search, value]: &[String; 2], level: usize| {
        let inner = indent(level + 4);
        format!(".replace(\n{inner}'{search}',\n{inner}{value},\n{})", indent(level))
    };

    let chain: String = replacements.iter().map(call).collect();
    let line = format!("const apiPath = {literal}{chain};");
    if level + width(&line) <= WIDTH {
        return line;
    }

    let start = format!("const apiPath = {literal}");
    if let [replacement] = replacements {
        if level + width(&start) + width(".replace(") <= WIDTH {
            return format!("{start}{};", broken(replacement, level));
        }
        return format!("const apiPath =\n{}{literal}{};", indent(level + 4), broken(replacement, level + 4));
    }

    let (mut code, inner) = if level + width(&start) <= WIDTH {
        (start, level + 4)
    } else {
        (format!("const apiPath =\n{}{literal}", indent(level + 4)), level + 8)
    };
    for (index, replacement) in replacements.iter().enumerate() {
        let call = call(replacement);
        let terminator = usize::from(index + 1 == replacements.len());
        code.push('\n');
        code.push_str(&indent(inner));
        code.push_str(&if inner + width(&call) + terminator <= WIDTH { call } else { broken(replacement, inner) });
    }
    code + ";"
}

/// A statement around an object type.
pub fn object(prefix: &str, body: &str, suffix: &str, level: usize) -> String {
    let line = format!("{prefix}{{ {body} }}{suffix}");
    if level + width(&line) <= WIDTH {
        return line;
    }
    let inner = indent(level + 4);
    let members: String =
        split(body, ';', true).iter().map(|member| format!("{inner}{}\n", self::member(member, level + 4))).collect();
    format!("{prefix}{{\n{members}{}}}{suffix}", indent(level))
}

fn member(member: &str, level: usize) -> String {
    if level + width(member) + 1 > WIDTH
        && let Some([label, body]) = captures(r"/^([^:{]+:\s)\{\s(.*)\s\}$/s", member)
    {
        return object(&label, &body, ";", level);
    }
    format!("{};", conditional(member, level))
}

/// A call with one argument.
pub fn call(callee: &str, argument: &str, suffix: &str, level: usize) -> String {
    let line = format!("{callee}({argument}){suffix}");
    if level + width(&line) <= WIDTH {
        return line;
    }
    format!("{callee}(\n{}{argument},\n{}){suffix}", indent(level + 4), indent(level))
}

/// A parameter whose type is a union or a tuple.
fn parameter(parameter: &str, level: usize) -> String {
    if level + width(parameter) < WIDTH {
        return parameter.to_owned();
    }

    let inner = indent(level + 4);
    if let Some([name, elements]) = captures(r"/^(\.\.\.\w+): \[(.+)\]$/", parameter) {
        if level + width(parameter) <= WIDTH {
            return parameter.to_owned();
        }
        let elements: String = split(&elements, ',', true)
            .iter()
            .map(|element| format!("{inner}{},\n", conditional(element, level + 4)))
            .collect();
        return format!("{name}: [\n{elements}{}]", indent(level));
    }

    let Some((label, kind)) = parameter.split_once(": ") else { return parameter.to_owned() };
    let options = split(kind, '|', true);
    if options.len() < 2 {
        return parameter.to_owned();
    }
    if width(&inner) + width(kind) < WIDTH {
        return format!("{label}:\n{inner}{kind}");
    }
    let options: Vec<String> = options.iter().map(|option| self::option(option, level + 4)).collect();
    format!("{label}:\n{inner}| {}", options.join(&format!("\n{inner}| ")))
}

fn intersection(kind: &str, level: usize) -> String {
    let parts = split(kind, '&', true);
    if level + width(kind) < WIDTH || parts.len() < 2 {
        return kind.to_owned();
    }
    parts.join(&format!(" &\n{}", indent(level + 4)))
}

/// A conditional type.
fn conditional(kind: &str, level: usize) -> String {
    if level + width(kind) < WIDTH {
        return kind.to_owned();
    }
    let Some([subject, bound, yes, no]) = captures(r"/^(.*?) extends (.*?) \? (.*) : (.*)$/", kind) else {
        return kind.to_owned();
    };
    let inner = indent(level + 4);
    format!(
        "{subject} extends {bound}\n{inner}? {}\n{inner}: {}",
        intersection(&yes, level + 6),
        intersection(&no, level + 6)
    )
}

/// An object type that is a member of another.
fn nested(member: &str, level: usize) -> String {
    let Some([label, body]) = captures(r"/^([^:]+): \{ (.+) \}$/", member) else { return member.to_owned() };
    let inner = indent(level + 4);
    let members: String = split(&body, ';', true).iter().map(|member| format!("{inner}{member};\n")).collect();
    format!("{label}: {{\n{members}{}}}", indent(level))
}

/// A member of a union. An object is aligned with what follows the `| `.
fn option(option: &str, level: usize) -> String {
    if level + 2 + width(option) <= WIDTH {
        return option.to_owned();
    }
    let Some([body]) = captures(r"/^\{ (.+) \}$/", option) else { return option.to_owned() };
    let inner = indent(level + 6);
    let members: String = split(&body, ';', true)
        .iter()
        .map(|member| {
            let mut member = conditional(member, level + 6);
            if level + 6 + width(&member) + 1 > WIDTH {
                member = nested(&member, level + 6);
            }
            format!("{inner}{member};\n")
        })
        .collect();
    format!("{{\n{members}{}}}", indent(level + 2))
}

/// A property of a model.
pub fn property(label: &str, kind: &str, level: usize, nullable: bool) -> String {
    if nullable {
        return nullable_property(label, kind, level);
    }

    let line = format!("{label}: {kind};");
    if level + width(&line) <= WIDTH {
        return line;
    }
    let Some([union]) = captures(r"/^\((.+)\)\[\]$/", kind) else { return line };
    let options = split(&union, '|', true);
    if options.len() < 2 {
        return line;
    }

    format!("{label}: (\n{}\n{})[];", union_lines(&options, level + 4), indent(level))
}

/// The members of a union on one line, or on one each.
fn union_lines(options: &[String], level: usize) -> String {
    let inner = indent(level);
    let line = options.join(" | ");
    if level + width(&line) <= WIDTH {
        format!("{inner}{line}")
    } else {
        format!("{inner}| {}", options.join(&format!("\n{inner}| ")))
    }
}

fn nullable_property(label: &str, kind: &str, level: usize) -> String {
    let union = format!("{kind} | null");
    let line = format!("{label}: {union};");
    if level + width(&line) <= WIDTH {
        return line;
    }

    let inner = indent(level + 4);
    if !kind.contains('<') && level + 4 + width(&union) < WIDTH {
        return format!("{label}:\n{inner}{union};");
    }
    let Some([options]) = captures(r"/^\((.+)\)\[\]$/", kind) else { return line };
    if level + 6 + width(kind) <= WIDTH {
        return format!("{label}:\n{inner}| {kind}\n{inner}| null;");
    }
    let member = format!("{inner}      | ");
    let options = split(&options, '|', true).join(&format!("\n{member}"));
    format!("{label}:\n{inner}| (\n{member}{options}\n{inner}  )[]\n{inner}| null;")
}

/// The type a method returns, after `prefix`.
fn returned(kind: &str, level: usize, suffix: &str, prefix: &str) -> String {
    if level + width(prefix) + width(kind) + width(suffix) <= WIDTH {
        return kind.to_owned();
    }
    let Some([name, union]) = captures(r"/^([\w.]+)<(.+)>$/", kind) else { return kind.to_owned() };
    let options = split(&union, '|', true);
    if options.len() < 2 {
        return kind.to_owned();
    }
    format!("{name}<\n{}\n{}>", union_lines(&options, level + 4), indent(level))
}

/// The signature of a method. `prefix` is the width of what the line holds
/// before it.
pub fn signature(name: &str, parameters: &[String], kind: &str, level: usize, suffix: &str, prefix: usize) -> String {
    let tail = format!("({}): {kind}{suffix}", parameters.join(", "));
    let line = format!("{name}{tail}");
    if level + width(&line) + prefix <= WIDTH && !line.contains('\n') {
        return line.trim_start_matches([' ', '\n', '\r', '\t', '\u{b}', '\0']).to_owned();
    }

    // Prettier opens the object of a lone parameter in place.
    let hugged = match parameters {
        [parameter] => captures::<2>(r"/^(\w+\??): \{ (.+) \}$/", parameter),
        _ => None,
    };

    // Generic parameters break first when the first line is too wide with them.
    let head = match (&hugged, parameters) {
        (_, []) => width(&line),
        (Some([label, _]), _) => width(name) + 1 + width(label) + 3,
        _ => width(name) + 1,
    };
    if let Some(start) = name.find('<')
        && level + head > WIDTH
        && level + width(&name[..start]) < WIDTH
    {
        let head = format!("{}{}", &name[..start], broken_generics(&name[start..], level));
        if level + 1 + width(&tail) <= WIDTH && !tail.contains('\n') {
            return head + &tail;
        }
        return head + &signature("", parameters, kind, level, suffix, 1);
    }

    let pad = indent(level);
    let inner = indent(level + 4);
    if let Some([label, body]) = hugged {
        let members: String = split(&body, ';', true)
            .iter()
            .map(|member| format!("{inner}{};\n", conditional(member, level + 4)))
            .collect();
        return format!("{name}({label}: {{\n{members}{pad}}}): {}{suffix}", returned(kind, level, suffix, "}): "));
    }

    let lines: String = parameters
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let rest = index + 1 == parameters.len() && parameter.starts_with("...");
            let mut rendered = self::parameter(parameter, level + 4);
            if rendered == *parameter {
                rendered = conditional(parameter, level + 4);
            }
            format!("{inner}{rendered}{}\n", if rest { "" } else { "," })
        })
        .collect();
    format!("{name}(\n{lines}{pad}): {}{suffix}", returned(kind, level, suffix, "): "))
}

/// The type of a property, after `left`.
pub fn typed(left: &str, kind: &str, level: usize) -> String {
    if level + width(left) + width(kind) + 2 <= WIDTH {
        return format!("{left} {kind}");
    }
    let Some([body]) = captures(r"/^\{ (.+) \}$/", kind) else {
        return format!("{left} {}", conditional(kind, level));
    };
    let inner = indent(level + 4);
    let members: String = split(&body, ';', true).iter().map(|member| format!("{inner}{member};\n")).collect();
    format!("{left} {{\n{members}{}}}", indent(level))
}
