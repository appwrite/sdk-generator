use php_std::{encoding, json::Flags, url};
use serde_json::Value as Json;
use twig_rs::{Array, Key, Value, runtime::Params};
use utopia_openapi::model::{Extensions, Named, SecurityScheme, Shared};

use super::{Arguments, Filters};
use crate::{
    Endpoint, Node, Subject,
    api::{self, Case},
    case,
    node::{self, json, list},
    pattern, permission, query,
};

/// What `trim()` removes.
pub(crate) const WHITESPACE: [char; 6] = [' ', '\n', '\r', '\t', '\u{b}', '\0'];

/// Adds the filters that the templates of every language can use.
pub(super) fn add(filters: &mut Filters) {
    add_text(filters);
    add_operations(filters);
    add_schemas(filters);
}

fn add_text(filters: &mut Filters) {
    let mut text = |name, run: fn(&str) -> String| {
        filters.add(name, &["value"], move |_, arguments| Ok(run(&arguments.text(0)?).into()));
    };
    text("caseLower", case::lower);
    text("caseUpper", case::upper);
    text("caseUcfirst", |value| case::upper_first(&case::camel(value)));
    text("caseUcwords", case::upper_words);
    text("caseLcfirst", case::lower_first);
    text("caseCamel", case::camel);
    text("caseDash", |value| case::separated(value, "-", &[' ', '_']));
    text("caseKebab", case::kebab);
    text("caseSlash", |value| case::separated(value, "/", &[' ', '_', '.']));
    text("caseDot", |value| case::separated(value, ".", &[' ', '_']));
    text("caseSnake", case::snake);
    text("caseSpace", case::spaced);
    text("caseSnakeExceptFirstDot", |value| match value.split_once('.') {
        Some((first, rest)) => format!("{first}.{}", case::snake(rest)),
        None => case::snake(value),
    });
    text("capitalizeFirst", case::upper_first);
    text("escapeComment", escape_comment);
    text("removeDollarSign", |value| value.replace('$', ""));
    text("unescape", encoding::html_entity_decode);
    text("stripMarkdown", strip_markdown);

    filters.add_safe("escapeDollarSign", &["value"], |_, arguments| {
        Ok(arguments.text(0)?.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").into())
    });
    filters.insert("wrap", Params::new().req("value").opt("width", 75).opt("prefix", ""), true, |_, arguments| {
        let width = usize::try_from(arguments.integer(1)).unwrap_or_default();
        let prefix = arguments.text(2)?;
        let value = arguments.text(0)?;
        let lines: Vec<String> =
            value.split('\n').map(|line| format!("{prefix}{}", wrap(line, width, &prefix))).collect();
        Ok(lines.join("\n").into())
    });

    for name in ["html", "caseHTML"] {
        filters.add_safe(name, &["value"], |_, arguments| Ok(arguments.value(0).clone()));
    }
    filters.add_safe("caseJson", &["value"], |_, arguments| {
        let value = arguments.value(0);
        Ok(match value {
            Value::Array(_) => crate::subject::encode(&node::to_json(value), Flags::default()).into(),
            _ => value.clone(),
        })
    });

    filters.add_safe("escapeKeyword", &["value"], |api, arguments| {
        Ok(api.language.escape_keyword(&arguments.text(0)?).into())
    });
    filters.add("identifier", &["value"], |api, arguments| Ok(api.language.identifier(&arguments.text(0)?).into()));
    filters.add("overrideIdentifier", &["value"], |api, arguments| {
        let name = arguments.text(0)?;
        let found = api.language.overrides().iter().find(|(reserved, _)| *reserved == name);
        Ok(found.map_or_else(|| arguments.value(0).clone(), |(_, replacement)| (*replacement).into()))
    });
}

fn add_operations(filters: &mut Filters) {
    filters.add("operations", &["tag"], |api, arguments| match arguments.node(0)? {
        Node::Tag(tag) => Ok(list(api.methods(&tag.name), |method| Node::Operation(method).into())),
        _ => Err(arguments.invalid("a tag")),
    });
    filters.add("methodName", &["operation"], |_, arguments| Ok(arguments.operation(0)?.method_name().into()));
    filters.add("methodType", &["operation"], |api, arguments| {
        Ok(api.method_type(arguments.operation(0)?).map_or(Value::Bool(false), |kind| kind.as_str().into()))
    });
    filters.add("textResponse", &["operation"], |api, arguments| {
        Ok(arguments.operation(0)?.is_text(&api.specification).into())
    });
    filters.add("streamResponse", &["operation"], |_, arguments| Ok(arguments.operation(0)?.is_stream().into()));
    filters.insert("parameters", Params::new().req("operation").opt("location", "all"), false, |api, arguments| {
        let operation = arguments.operation(0)?;
        let parameters = match arguments.text(1)?.as_str() {
            "all" => api.parameters(operation),
            "body" => api::body_parameters(operation),
            location => operation
                .parameters
                .iter()
                .filter(|parameter| node::location_name(parameter.location) == location)
                .cloned()
                .collect(),
        };
        Ok(list(parameters, |parameter| Node::Parameter(parameter).into()))
    });
    filters.add("uploadIdParameter", &["operation"], |_, arguments| {
        Ok(api::upload_id(arguments.operation(0)?).map(Node::Parameter).into())
    });
    filters.add("configKey", &["parameter", "operation"], |_, arguments| match arguments.node(0)? {
        Node::Parameter(parameter) => Ok(api::config_key(parameter, arguments.operation(1)?).into()),
        _ => Err(arguments.invalid("a parameter")),
    });
    filters.add("responseModel", &["operation"], |_, arguments| {
        Ok(arguments.operation(0)?.response_models().into_iter().next().unwrap_or_default().into())
    });
    for name in ["responseModels", "getValidResponseModels"] {
        filters.add(name, &["operation"], |_, arguments| {
            Ok(list(api::response_models(arguments.operation(0)?), Value::from))
        });
    }
    filters.add("responseCases", &["operation"], |api, arguments| {
        Ok(list(api.response_cases(arguments.operation(0)?)?, |case| {
            let mut value = Array::new();
            value.insert_str("model", case.model.as_str().into());
            value.insert_str("conditions", conditions(&case));
            value.into()
        }))
    });
    filters.add("responseDiscriminator", &["operation"], |api, arguments| {
        let mut models = Array::new();
        for case in api.response_cases(arguments.operation(0)?)? {
            models.insert(Key::from_str_normalized(&case.model), conditions(&case));
        }
        Ok(models.into())
    });
    filters.add("consumes", &["operation"], |_, arguments| {
        let content = arguments.operation(0)?.request_body.iter().flat_map(|body| body.content.keys());
        Ok(list(content, |name| name.as_str().into()))
    });
    filters
        .add("produces", &["operation"], |_, arguments| Ok(list(api::produces(arguments.operation(0)?), Value::from)));
    filters.add("methodHeaders", &["operation"], |api, arguments| {
        let mut headers = Array::new();
        for (name, value) in api.headers(arguments.operation(0)?) {
            headers.insert_str(name, value.into());
        }
        Ok(headers.into())
    });
    filters.add("securitySchemes", &["operation"], |api, arguments| {
        Ok(schemes(&api.auth_schemes(arguments.operation(0)?, false)))
    });
    filters.add("locationSchemes", &["operation"], |api, arguments| {
        Ok(schemes(&api.auth_schemes(arguments.operation(0)?, true)))
    });
    filters.add("securityHeaders", &["operation"], |api, arguments| {
        Ok(schemes(&api.security_headers(arguments.operation(0)?)))
    });
    filters.add("securityQueries", &["operation"], |api, arguments| {
        Ok(schemes(&api.security_queries(arguments.operation(0)?)))
    });
    filters.add("fullPath", &["operation"], |api, arguments| {
        let server = api.specification.servers.first().map_or("", |server| &server.url);
        let base = url::parse_url(server.as_bytes()).and_then(|url| url.path().map(|path| path.into_owned()));
        let base = base.filter(|path| path != b"0").unwrap_or_default();
        Ok(format!("{}{}", String::from_utf8_lossy(&base), arguments.operation(0)?.path).into())
    });
    filters.add("endpoint", &["spec"], |_, arguments| match arguments.node(0)? {
        Node::Specification(specification) => {
            Ok(specification.servers.first().map_or("https://example.com", |server| &server.url).into())
        }
        _ => Err(arguments.invalid("the document")),
    });
    filters.insert(
        "appwrite",
        Params::new().req("value").req("key").opt("default", Value::Null),
        false,
        |_, arguments| {
            let extensions = match arguments.node(0)? {
                Node::Operation(operation) => &operation.extensions,
                Node::SecurityScheme(scheme) => &scheme.extensions,
                _ => return Err(arguments.invalid("an operation or security scheme")),
            };
            let appwrite = extensions.get(crate::extension::APPWRITE).and_then(Json::as_object);
            Ok(appwrite.map_or_else(|| arguments.value(2).clone(), |appwrite| extension(appwrite, arguments)))
        },
    );
}

fn add_schemas(filters: &mut Filters) {
    filters.insert("typeName", Params::new().req("value").opt("spec", Value::Null), true, |api, arguments| {
        Ok(api.language.type_name(arguments.subject(0)?, api)?.into())
    });
    filters.add_safe("paramExample", &["value"], |api, arguments| Ok(api.example(arguments.subject(0)?).into()));
    filters.add("omitExample", &["value"], |_, arguments| Ok(arguments.subject(0)?.omits_example().into()));
    filters.add("schemaName", &["schema"], |api, arguments| match arguments.node(0)? {
        Node::Schema(schema) => Ok(api.schema_name(schema).into()),
        _ => Err(arguments.invalid("a schema")),
    });
    filters.add("schemaType", &["value"], |_, arguments| Ok(arguments.subject(0)?.schema_type().as_str().into()));
    filters.add("schemaModel", &["value"], |_, arguments| Ok(arguments.subject(0)?.model().unwrap_or_default().into()));
    filters.add("schemaModels", &["value"], |_, arguments| Ok(list(arguments.subject(0)?.models(), Value::from)));
    filters.add("schemaSecret", &["value"], |_, arguments| Ok(arguments.subject(0)?.is_secret().into()));
    filters.add("schemaRequired", &["value"], |api, arguments| Ok(api.is_required(arguments.subject(0)?).into()));
    filters.add("schemaNullable", &["value"], |api, arguments| Ok(api.is_nullable(arguments.subject(0)?).into()));
    filters.add("schemaExample", &["value"], |_, arguments| Ok(json(&arguments.subject(0)?.schema().example)));
    filters.add("schemaDefault", &["value"], |_, arguments| Ok(json(&arguments.subject(0)?.schema().default)));
    filters.add("modelDefault", &["value"], |api, arguments| {
        let subject = arguments.subject(0)?;
        Ok(json(&api.language.model_default(subject, api.is_required(subject))))
    });
    filters.add("arraySchema", &["value"], |_, arguments| {
        Ok(arguments.subject(0)?.items().cloned().map(Node::Schema).into())
    });
    filters.insert(
        "extension",
        Params::new().req("value").req("key").opt("default", Value::Null),
        false,
        |_, arguments| Ok(extension(&arguments.subject(0)?.schema().extensions, arguments)),
    );
    filters.add("enumName", &["value"], |api, arguments| Ok(api.enum_name(arguments.subject(0)?).into()));
    filters.add("enumKeys", &["value"], |api, arguments| {
        Ok(list(api.language.enum_keys(arguments.subject(0)?), Value::from))
    });
    filters.add("enumValues", &["value"], |api, arguments| Ok(list(api.enum_values(arguments.subject(0)?), json)));
    filters
        .add("enumSuggestions", &["value"], |_, arguments| Ok(list(&arguments.subject(0)?.enum_schema().values, json)));
    filters.add("usesEnumType", &["value"], |api, arguments| Ok(api.uses_enum_type(arguments.subject(0)?).into()));
    filters.add("openEnum", &["value"], |_, arguments| Ok(arguments.subject(0)?.is_open_string_enum().into()));
    filters.add("hasPermissionParam", &["value"], |_, arguments| {
        Ok(has_example(arguments, |example| permission::parse(example).is_some())?.into())
    });
    filters.add("hasQueryParam", &["value"], |_, arguments| {
        Ok(has_example(arguments, |example| query::parse(example).is_some())?.into())
    });
}

fn has_example(arguments: &Arguments, matches: fn(&str) -> bool) -> crate::Result<bool> {
    Ok(arguments
        .array(0)?
        .values()
        .filter_map(|value| Node::of(value)?.subject())
        .any(|subject: Subject<'_>| subject.example().as_str().is_some_and(matches)))
}

fn extension(extensions: &Extensions, arguments: &Arguments) -> Value {
    let key = arguments.value(1).as_str().unwrap_or_default();
    extensions.get(key).filter(|value| !value.is_null()).map_or_else(|| arguments.value(2).clone(), json)
}

fn conditions(case: &Case) -> Value {
    let conditions =
        case.conditions.iter().map(|(name, value)| (Key::from_str_normalized(name), value.as_str().into()));
    Value::array(conditions.collect())
}

fn schemes(schemes: &Named<Shared<SecurityScheme>>) -> Value {
    node::named(schemes, |scheme| Node::SecurityScheme(scheme.clone()).into())
}

/// Prose in a comment must not end it. A block comment ends at `*/`, and nests
/// at `/*` in Kotlin and Swift. A line comment ends at a line break, which is
/// `\r` in Swift, Dart and Python, and U+0085, U+2028 or U+2029 in C#. Every
/// break becomes `\n`, so a template that prefixes each line keeps all of them
/// in the comment.
fn escape_comment(value: &str) -> String {
    value
        .replace("*/", r"*\/")
        .replace("/*", r"/\*")
        .replace("\r\n", "\n")
        .replace(['\r', '\u{85}', '\u{2028}', '\u{2029}'], "\n")
}

/// Writes Markdown as plain text. A web address stays, for people to open. A
/// link to a page of the documentation goes, since it leads nowhere in a
/// terminal.
fn strip_markdown(value: &str) -> String {
    let mut plain = String::with_capacity(value.len());
    let mut rest = value;
    while let Some((before, label, address, after)) = split_link(rest) {
        plain.push_str(before);
        plain.push_str(label);
        if pattern::matches(r"/^https?:\/\//i", address) {
            plain.push_str(&format!(" ({address})"));
        }
        rest = after;
    }
    plain.push_str(rest);
    let plain = pattern::replace(r"/\*\*(.+?)\*\*/", "$1", &plain);
    pattern::replace("/__(.+?)__/", "$1", &plain)
}

/// The text before the first `[label](address)`, the link and the text after.
fn split_link(value: &str) -> Option<(&str, &str, &str, &str)> {
    let mut from = 0;
    loop {
        let open = from + value[from..].find('[')?;
        let label = &value[open + 1..];
        let close = label.find(']')?;
        if close > 0
            && let Some(address) = label[close..].strip_prefix("](")
            && let Some(end) = address.find(')').filter(|end| *end > 0)
        {
            return Some((&value[..open], &label[..close], trim(&address[..end]), &address[end + 1..]));
        }
        from = open + 1;
    }
}

/// `trim()`.
pub(crate) fn trim(value: &str) -> &str {
    value.trim_matches(WHITESPACE)
}

/// `wordwrap()`, which counts bytes and leaves longer words whole. `prefix` is
/// what every line after the first starts with.
pub(crate) fn wrap(line: &str, width: usize, prefix: &str) -> String {
    let separator = format!("\n{prefix}");
    let mut wrapped = String::with_capacity(line.len());
    let (mut start, mut space) = (0, 0);
    for (index, byte) in line.bytes().enumerate() {
        if byte == b' ' {
            if index - start >= width {
                wrapped.push_str(&line[start..index]);
                wrapped.push_str(&separator);
                start = index + 1;
            }
            space = index;
        } else if index - start >= width && start < space {
            wrapped.push_str(&line[start..space]);
            wrapped.push_str(&separator);
            start = space + 1;
            space = start;
        }
    }
    wrapped.push_str(&line[start..]);
    wrapped
}
