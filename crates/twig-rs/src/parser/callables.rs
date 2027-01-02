//! Resolution of filters, functions and tests during parsing, and the
//! argument extraction used by functions that parse their own arguments.

use super::Parser;
use crate::ast::{Attr, Node, expr};
use crate::env::{Filter, Function, Test};
use crate::error::Error;
use crate::token::{TokenType, Values};
use std::sync::Arc;

impl Parser<'_> {
    fn source_label(&self) -> String {
        let src = self.stream.source();
        if src.path().is_empty() {
            src.name()
        } else {
            src.path()
        }
        .to_owned()
    }

    /// `Parser::getFunction()`.
    pub fn get_function(&mut self, name: &str, line: usize) -> Result<Arc<Function>, Error> {
        let Some(function) = self.env.function(name) else {
            if self.state.ignore_unknown {
                return Ok(Arc::new(Function::new(name)));
            }
            let mut e = self.error(format!("Unknown \"{name}\" function."), line);
            let names = self.env.function_names();
            e.add_suggestions(name, &names.iter().map(String::as_str).collect::<Vec<_>>());
            return Err(e);
        };
        if let Some(d) = function.deprecation(Some(&self.source_label()), Some(line)) {
            self.deprecate(d);
        }
        Ok(function)
    }

    /// `Parser::getFilter()`.
    pub fn get_filter(&mut self, name: &str, line: usize) -> Result<Arc<Filter>, Error> {
        let Some(filter) = self.env.filter(name) else {
            if self.state.ignore_unknown {
                return Ok(Arc::new(Filter::new(name)));
            }
            let mut e = self.error(format!("Unknown \"{name}\" filter."), line);
            let names = self.env.filter_names();
            e.add_suggestions(name, &names.iter().map(String::as_str).collect::<Vec<_>>());
            return Err(e);
        };
        if let Some(d) = filter.deprecation(Some(&self.source_label()), Some(line)) {
            self.deprecate(d);
        }
        Ok(filter)
    }

    /// `Parser::getTest()`: reads the test name (one or two words) from the stream.
    pub fn get_test(&mut self, line: usize) -> Result<Arc<Test>, Error> {
        let mut name = self.expect(TokenType::Name)?.str_value().to_owned();
        if self.stream.test(TokenType::Name, Values::Any) {
            name = format!("{name} {}", self.stream.current().str_value());
            self.stream.next()?;
        }
        let Some(test) = self.env.test(&name) else {
            if self.state.ignore_unknown {
                return Ok(Arc::new(Test::new(&name)));
            }
            let mut e = self.error(format!("Unknown \"{name}\" test."), line);
            let names = self.env.test_names();
            e.add_suggestions(&name, &names.iter().map(String::as_str).collect::<Vec<_>>());
            return Err(e);
        };
        if let Some(d) = test.deprecation(
            Some(&self.source_label()),
            Some(self.stream.current().line()),
        ) {
            self.deprecate(d);
        }
        Ok(test)
    }
}

/// A parameter of the PHP signature a parser-callable function mimics.
pub struct Param {
    /// The parameter name.
    pub name: &'static str,
    /// `true` when the parameter has a `null` default.
    pub optional: bool,
}

fn normalize(name: &str) -> String {
    name.replace('_', "").to_lowercase()
}

fn snake_case(name: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = name.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if c.is_uppercase() && i > 0 {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            if prev.is_lowercase() || prev.is_ascii_digit() || (prev.is_uppercase() && next_lower) {
                out.push('_');
            }
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn is_positional(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_digit())
}

/// `CallableArgumentsExtractor::extractArguments()` for a non-variadic function
/// with the given signature. Returns the arguments in signature order.
pub fn extract_arguments(
    function_name: &str,
    params: &[Param],
    arguments: &Node,
    line: usize,
    parser: &Parser<'_>,
) -> Result<Vec<Node>, Error> {
    let what = format!("function \"{function_name}\"");
    let mut extracted: Vec<(String, Node)> = Vec::new();
    let mut named = false;
    for (key, node) in arguments.children() {
        if !is_positional(key) {
            named = true;
        } else if named {
            return Err(parser.error(
                format!("Positional arguments cannot be used after named arguments for {what}."),
                line,
            ));
        }
        extracted.push((normalize(key), node.clone()));
    }
    if !named {
        let required = params.iter().filter(|p| !p.optional).count();
        if extracted.len() < required {
            let name = snake_case(params.get(extracted.len()).map_or("", |p| p.name));
            return Err(parser.error(
                format!("Value for argument \"{name}\" is required for {what}."),
                line,
            ));
        }
        return Ok(extracted.into_iter().map(|(_, n)| n).collect());
    }
    let mut result: Vec<Node> = Vec::new();
    let mut optional: Vec<Node> = Vec::new();
    let mut pos = 0usize;
    let take = |extracted: &mut Vec<(String, Node)>, key: &str| {
        extracted
            .iter()
            .position(|(k, _)| k == key)
            .map(|i| extracted.remove(i).1)
    };
    for param in params {
        let normalized = normalize(param.name);
        let pos_key = pos.to_string();
        if extracted.iter().any(|(k, _)| *k == normalized) {
            if extracted.iter().any(|(k, _)| *k == pos_key) {
                return Err(parser.error(
                    format!("Argument \"{}\" is defined twice for {what}.", param.name),
                    line,
                ));
            }
            result.append(&mut optional);
            if let Some(n) = take(&mut extracted, &normalized) {
                result.push(n);
            }
        } else if extracted.iter().any(|(k, _)| *k == pos_key) {
            result.append(&mut optional);
            if let Some(n) = take(&mut extracted, &pos_key) {
                result.push(n);
            }
            pos += 1;
        } else if param.optional {
            optional.push(expr::constant(Attr::Null, line));
        } else {
            return Err(parser.error(
                format!(
                    "Value for argument \"{}\" is required for {what}.",
                    snake_case(param.name)
                ),
                line,
            ));
        }
    }
    if let Some((_, first)) = extracted.first() {
        let keys: Vec<&str> = extracted.iter().map(|(k, _)| k.as_str()).collect();
        let names: Vec<String> = params.iter().map(|p| snake_case(p.name)).collect();
        return Err(parser.error(
            format!(
                "Unknown argument{} \"{}\" for function \"{function_name}({})\".",
                if keys.len() > 1 { "s" } else { "" },
                keys.join("\", \""),
                names.join(", ")
            ),
            first.line(),
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{normalize, snake_case};

    /// `CallableArgumentsExtractorTest::getGetArgumentsConversionData()`: the spellings of
    /// one argument all normalise to the same key.
    #[test]
    fn argument_spellings_normalise_to_one_key() {
        for (a, b) in [
            ("some_name", "some_name"),
            ("someName", "some_name"),
            ("no_svg", "noSVG"),
            ("error_404", "error404"),
            ("errCode_404", "err_code_404"),
            ("errCode404", "err_code_404"),
            ("aBc", "a_b_c"),
            ("aBC", "a_b_c"),
        ] {
            assert_eq!(normalize(a), normalize(b), "{a} vs {b}");
        }
    }

    #[test]
    fn snake_case_conversion() {
        for (camel, snake) in [
            ("someName", "some_name"),
            ("noSVG", "no_svg"),
            ("errCode404", "err_code404"),
            ("aBc", "a_bc"),
            ("already_snake", "already_snake"),
            ("XMLHttp", "xml_http"),
        ] {
            assert_eq!(snake_case(camel), snake, "{camel}");
        }
    }
}
