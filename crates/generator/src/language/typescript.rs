mod defaults;
mod files;
mod layout;
mod literal;

use indexmap::IndexSet;
use php_std::{
    json::{self, Flags},
    string, value,
};
use serde_json::Value as Json;
use twig_rs::{Value, runtime::Params};
use utopia_openapi::{
    Specification,
    model::{
        AdditionalProperties, HttpMethod, Kind, ObjectSchema, Operation, Parameter, ParameterLocation, Schema, Shared,
    },
};

use self::layout::Call;
use super::Language;
use crate::{
    Api, Arguments, Endpoint, File, Filters, MethodType, Node, Result, SchemaType, Subject, case, pattern,
    permission::{self, Permission},
    query::{self, Argument, Query},
    subject,
};

const KEYWORDS: &[&str] = &[
    "abstract",
    "arguments",
    "await",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "console",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "double",
    "else",
    "enum",
    "eval",
    "export",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "function",
    "goto",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "int",
    "interface",
    "let",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "volatile",
    "while",
    "with",
    "yield",
    "path",
];

/// An SDK in TypeScript.
#[derive(Debug, Clone, Copy)]
pub struct TypeScript {
    name: &'static str,
    files: fn() -> Vec<File>,
    /// The type of a file.
    file: &'static str,
    file_example: &'static str,
    /// What the examples write before the name of a class.
    prefix: &'static str,
    /// What a method returns that answers with a file.
    location: &'static str,
    /// What a method returns that leads the browser to another page.
    web_auth: &'static str,
}

impl TypeScript {
    /// The SDK for browsers.
    pub const WEB: Self = Self {
        name: "Web",
        files: files::web,
        file: "File",
        file_example: "document.getElementById('uploader').files[0]",
        prefix: "",
        location: "string",
        web_auth: "void | string",
    };

    /// The SDK for Node.js.
    pub const NODE: Self = Self {
        name: "NodeJS",
        files: files::node,
        file: "File | InputFile",
        file_example: "InputFile.fromPath('/path/to/file', 'filename')",
        prefix: "sdk.",
        location: "Promise<ArrayBuffer>",
        web_auth: "Promise<string>",
    };

    /// The SDK for React Native, where a file is what its pickers return.
    pub const REACT_NATIVE: Self = Self {
        name: "ReactNative",
        files: files::react_native,
        file: "{ name: string; type: string; size: number; uri: string }",
        file_example: "{ name: 'image.png', type: 'image/png', size: 1024, uri: 'file:///path/to/image.png' }",
        prefix: "",
        location: "Promise<ArrayBuffer>",
        web_auth: "void | URL",
    };

    fn type_of(self, subject: Subject<'_>, api: &Api) -> String {
        let items = subject.items();
        if subject.schema_type() == SchemaType::File {
            return self.file.to_owned();
        }
        if items.is_some_and(|items| Subject::from(items).schema_type() == SchemaType::File)
            && self.file.contains(" | ")
        {
            return list_of(self.file);
        }

        if !subject.enum_schema().values.is_empty() {
            let name = api.enum_name(subject);
            let name = case::pascal(if name.is_empty() { subject.name().unwrap_or_default() } else { &name });
            return match (subject.is_open_string_enum(), items) {
                (false, None) => name,
                (false, Some(_)) => format!("{name}[]"),
                (true, None) => format!("{name} | (string & {{}})"),
                (true, Some(_)) => format!("({name} | (string & {{}}))[]"),
            };
        }

        let models = subject.models();
        if !models.is_empty() {
            let union: Vec<String> = models.iter().map(|model| format!("Models.{}", case::pascal(model))).collect();
            let union = union.join(" | ");
            return match items {
                None => union,
                Some(_) if models.len() > 1 => list_of(&union),
                Some(_) => format!("{union}[]"),
            };
        }

        match subject.schema_type() {
            SchemaType::Integer | SchemaType::Number if subject.schema().format.as_deref() == Some("int64") => {
                "number | bigint".to_owned()
            }
            SchemaType::Integer | SchemaType::Number => "number".to_owned(),
            SchemaType::String => "string".to_owned(),
            SchemaType::Boolean => "boolean".to_owned(),
            SchemaType::File => self.file.to_owned(),
            SchemaType::Array => {
                let items = items.unwrap_or_else(|| subject.schema());
                // The published SDKs leave lists of lists in a parameter untyped.
                if matches!(subject, Subject::Parameter(_)) && matches!(items.kind, Kind::Array(_)) {
                    return "any[][]".to_owned();
                }
                format!("{}[]", self.type_of(items.into(), api))
            }
            SchemaType::Object => "Record<string, any>".to_owned(),
        }
    }

    /// The type of a parameter of a method.
    fn parameter_type(self, subject: Subject<'_>, operation: &Operation, api: &Api) -> String {
        let kind = self.request_type(subject, operation, api);
        // A part of a multipart body is there or not, never null.
        let part = operation.multipart().is_some_and(|body| match &body.kind {
            Kind::Object(object) => object.properties.values().any(|part| Shared::ptr_eq(part, subject.schema())),
            _ => false,
        });
        if !subject.schema().nullable || part {
            kind
        } else if kind.contains(" extends ") {
            format!("({kind}) | null")
        } else {
            format!("{kind} | null")
        }
    }

    fn request_type(self, subject: Subject<'_>, operation: &Operation, api: &Api) -> String {
        let is_object = subject.schema_type() == SchemaType::Object;
        if is_object {
            let models = operation.response_models();
            let model = models.first().map_or("", String::as_str);
            if model == "user" {
                return "Partial<Preferences>".to_owned();
            }
            if matches!(model, "document" | "row") {
                let generic = case::pascal(model);
                let known = format!(
                    "{generic} extends Models.Default{generic} ? Partial<Models.{generic}> & Record<string, any> : Partial<Models.{generic}> &"
                );
                let others = format!("Omit<{generic}, keyof Models.{generic}>");
                match operation.method {
                    HttpMethod::Post => return format!("{known} {others}"),
                    HttpMethod::Patch | HttpMethod::Put => return format!("{known} Partial<{others}>"),
                    _ => {}
                }
            }
        }
        if subject.models().is_empty() {
            if subject.items().is_some_and(|items| Subject::from(items).schema_type() == SchemaType::Object) {
                return "object[]".to_owned();
            }
            if is_object {
                return "object".to_owned();
            }
        }
        self.type_of(subject, api)
    }

    /// The type of a property of a model, as written between the models.
    fn property_type(self, subject: Subject<'_>, api: &Api) -> String {
        let models = subject.models();
        let is_list = subject.items().is_some();
        if models.len() > 1 && !is_list {
            return "object".to_owned();
        }
        if models.is_empty() {
            return match subject.schema_type() {
                SchemaType::Object => "object".to_owned(),
                _ => self.type_of(subject, api),
            };
        }

        let types: Vec<String> = models
            .iter()
            .map(|model| {
                let name = case::pascal(model);
                let qualifier = if models.len() > 1 { "Models." } else { "" };
                format!("{qualifier}{name}{}", other_generics(model, &name, &api.specification))
            })
            .collect();
        let union = types.join(" | ");
        match (is_list, types.len()) {
            (false, _) => union,
            (true, 1) => format!("{union}[]"),
            (true, _) => list_of(&union),
        }
    }

    fn return_type(self, operation: &Operation, api: &Api) -> String {
        if operation.is_stream() {
            return "AsyncGenerator<StreamEvent, void, undefined>".to_owned();
        }
        match api.method_type(operation) {
            Some(MethodType::WebAuth) => return self.web_auth.to_owned(),
            Some(MethodType::Location) => return self.location.to_owned(),
            _ => {}
        }
        if operation.is_text(&api.specification) {
            return "Promise<string>".to_owned();
        }

        let models: Vec<String> = operation
            .response_models()
            .iter()
            .filter(|model| *model != "any")
            .map(|model| {
                let name = case::pascal(model);
                let generic = object(model, &api.specification).is_some_and(takes_others);
                let qualifier = if generic { "" } else { "Models." };
                format!("{qualifier}{name}{}", other_generics(model, &name, &api.specification))
            })
            .collect();
        if models.is_empty() { "Promise<{}>".to_owned() } else { format!("Promise<{}>", models.join(" | ")) }
    }

    /// The arguments after the first, as a rest parameter.
    fn rest(self, operation: &Operation, api: &Api) -> String {
        let mut elements: Vec<String> = api
            .parameters(operation)
            .iter()
            .skip(1)
            .map(|parameter| layout::element(&self.parameter_type(parameter.into(), operation, api)))
            .collect();
        if is_upload(operation) {
            elements.push(layout::element("(progress: UploadProgress) => void"));
        }
        if elements.is_empty() { String::new() } else { format!("...rest: [{}]", elements.join(", ")) }
    }

    fn overload(self, operation: &Operation, api: &Api) -> String {
        let parameters = api.parameters(operation);
        let first =
            parameters.first().map(|first| self.parameter_type(first.into(), operation, api)).unwrap_or_default();

        let mut keys = Vec::new();
        if !["string", "number", "boolean"].iter().any(|primitive| first.starts_with(primitive)) {
            keys.extend(parameters.iter().map(|parameter| self.escape_keyword(&case::identifier(&parameter.name))));
            if is_upload(operation) {
                keys.push("onProgress".to_owned());
            }
        }
        let keys: Vec<String> = keys.iter().map(|key| format!("'{key}' in paramsOrFirst")).collect();
        let required = parameters.iter().any(|parameter| parameter.required);
        layout::overload(required, &keys, !self.rest(operation, api).is_empty())
    }

    fn permissions(self, permissions: &[Permission]) -> String {
        let prefix = self.prefix;
        let permissions: Vec<String> = permissions
            .iter()
            .map(|permission| {
                let arguments: Vec<String> = permission.arguments().map(|argument| format!("'{argument}'")).collect();
                let Permission { action, role, .. } = permission;
                format!("{prefix}Permission.{action}({prefix}Role.{role}({}))", arguments.join(", "))
            })
            .collect();
        format!("[{}]", permissions.join(", "))
    }

    /// Queries on one line, which [`layout::entry`] breaks, unless one of them
    /// is too wide for a line of its own.
    fn queries(self, queries: &[Query]) -> String {
        let inner = layout::indent(8);
        let queries: Vec<String> = queries.iter().map(|query| self.query(query, 8)).collect();
        if queries.iter().any(|query| query.contains('\n')) {
            let lines: String = queries.iter().map(|query| format!("{inner}{query},\n")).collect();
            format!("[\n{lines}{}]", layout::indent(4))
        } else {
            format!("[{}]", queries.join(", "))
        }
    }

    fn query(self, query: &Query, level: usize) -> String {
        let inline = self.inline_query(query);
        let [Argument::Queries(queries)] = query.arguments.as_slice() else { return inline };
        if level + layout::width(&inline) < layout::WIDTH {
            return inline;
        }

        let inner = layout::indent(level + 4);
        let lines: String = queries.iter().map(|query| format!("{inner}{},\n", self.query(query, level + 4))).collect();
        format!("{}Query.{}([\n{lines}{}])", self.prefix, query.method, layout::indent(level))
    }

    fn inline_query(self, query: &Query) -> String {
        let arguments: Vec<String> = query
            .arguments
            .iter()
            .map(|argument| match argument {
                Argument::Queries(queries) => {
                    let queries: Vec<String> = queries.iter().map(|query| self.inline_query(query)).collect();
                    format!("[{}]", queries.join(", "))
                }
                Argument::Value(_, value) => query_value(value),
            })
            .collect();
        format!("{}Query.{}({})", self.prefix, query.method, arguments.join(", "))
    }

    /// The member of an enumeration that an example uses.
    fn enum_example(self, subject: Subject<'_>) -> String {
        let values = &subject.enum_schema().values;
        let Some(first) = values.first() else { return String::new() };
        let keys = self.enum_keys(subject);
        let name = subject.enum_string().and_then(|string| string.enum_name.as_deref());
        let title = || subject.enum_schema().title.as_deref().unwrap_or_default();
        let name = case::pascal(name.or(subject.name()).unwrap_or_else(title));

        let member = |value: &Json| {
            let text = |value: &Json| value::to_string(value).unwrap_or_default();
            let member = match values.iter().position(|candidate| candidate == value) {
                Some(index) => keys.get(index).filter(|key| !key.is_empty()).cloned().unwrap_or_else(|| text(value)),
                None => keys.first().cloned().unwrap_or_else(|| text(first)),
            };
            format!("{}{name}.{}", self.prefix, case::pascal(&member))
        };

        let example = subject.example();
        if subject.items().is_none() {
            return member(if subject::has_example(&example) { &example } else { first });
        }
        let decoded = example.as_str().and_then(decode).unwrap_or_default();
        let mut members: Vec<String> = match &decoded {
            Json::Array(_) | Json::Object(_) => value::array_values(&decoded).map(member).collect(),
            _ => Vec::new(),
        };
        if members.is_empty() {
            members.push(member(first));
        }
        format!("[{}]", members.join(", "))
    }
}

impl Language for TypeScript {
    fn name(&self) -> &'static str {
        self.name
    }

    fn files(&self) -> Vec<File> {
        (self.files)()
    }

    fn type_name(&self, subject: Subject<'_>, api: &Api) -> Result<String> {
        Ok(self.type_of(subject, api))
    }

    fn example(&self, subject: Subject<'_>) -> String {
        let schema_type = subject.schema_type();
        let example = subject.example();
        if schema_type == SchemaType::File {
            return self.file_example.to_owned();
        }
        if !subject::has_example(&example) {
            return match schema_type {
                SchemaType::Array => "[]".to_owned(),
                SchemaType::File => self.file_example.to_owned(),
                SchemaType::Integer | SchemaType::Number | SchemaType::Boolean => scalar_example(subject),
                SchemaType::Object => "{}".to_owned(),
                SchemaType::String if subject.omits_example() => "undefined".to_owned(),
                SchemaType::String => "''".to_owned(),
            };
        }

        let text = value::to_string(&example).unwrap_or_default();
        match schema_type {
            SchemaType::Array => {
                if let Some(permissions) = permission::parse(&text) {
                    self.permissions(&permissions)
                } else if let Some(queries) = query::parse(&text) {
                    self.queries(&queries)
                } else {
                    object_example(&text)
                }
            }
            SchemaType::Integer | SchemaType::Number | SchemaType::File => text,
            SchemaType::Boolean => value::truthy(&example).to_string(),
            SchemaType::Object => object_example(&text),
            SchemaType::String => literal::string(&text),
        }
    }

    fn keywords(&self) -> &'static [&'static str] {
        KEYWORDS
    }

    fn supports_streams(&self) -> bool {
        true
    }

    fn keeps_open_enums(&self) -> bool {
        true
    }

    fn add_filters(&self, filters: &mut Filters) {
        add_layouts(filters);
        add_types(filters, *self);
    }
}

fn add_layouts(filters: &mut Filters) {
    filters.add("caseEnumKey", &["value"], |_, arguments| Ok(case::pascal(&arguments.text(0)?).into()));
    filters.add("trimLines", &["value"], |_, arguments| {
        Ok(pattern::replace(r"/[ \t]+$/m", "", &arguments.text(0)?).into())
    });
    filters.add("tsKey", &["value"], |_, arguments| Ok(literal::key(&arguments.text(0)?).into()));
    filters.add_safe("jsKey", &["value"], |_, arguments| Ok(literal::key(&arguments.text(0)?).into()));
    filters.add_safe("jsString", &["value"], |_, arguments| Ok(literal::string(&arguments.text(0)?).into()));

    let parameters = Params::new().req("operands").opt("indent", 8).opt("operator", "&&");
    filters.insert("jsGuard", parameters, true, |_, arguments| {
        Ok(layout::guard(&trimmed(arguments, 0)?, level(arguments, 1), &arguments.text(2)?).into())
    });
    let parameters = Params::new().req("parameter").req("variable").opt("indent", 8);
    filters.insert("jsRequiredGuard", parameters, true, |_, arguments| match arguments.node(0)? {
        Node::Parameter(parameter) => Ok(required_guard(parameter, &arguments.text(1)?, level(arguments, 2)).into()),
        _ => Err(arguments.invalid("a parameter")),
    });
    filters.insert(
        "jsClientChain",
        Params::new().req("calls").opt("constructor", "new Client()"),
        true,
        |_, arguments| {
            let calls = arguments.array(0)?.values().map(|call| {
                let field = |name: &str| text(call.as_array().and_then(|call| call.get(&name.into())));
                Call { method: field("call"), argument: field("argument"), comment: field("comment") }
            });
            Ok(layout::client(&calls.collect::<Vec<_>>(), &arguments.text(1)?).into())
        },
    );
    let parameters =
        Params::new().req("callee").req("arguments").opt("indent", 8).opt("suffix", ";").opt("prefixWidth", 0);
    filters.insert("jsArgs", parameters, true, |_, arguments| {
        let list = trimmed(arguments, 1)?;
        let suffix = arguments.text(3)?;
        Ok(layout::arguments(&arguments.text(0)?, &list, level(arguments, 2), &suffix, level(arguments, 4)).into())
    });
    filters.insert("jsAssign", Params::new().req("lhs").req("rhs").opt("indent", 8), true, |_, arguments| {
        Ok(layout::assignment(&arguments.text(0)?, &arguments.text(1)?, level(arguments, 2)).into())
    });
    let parameters = Params::new().req("key").req("value").opt("comment", "").opt("indent", 4);
    filters.insert("jsExampleEntry", parameters, true, |_, arguments| {
        let [key, value, comment] = [arguments.text(0)?, arguments.text(1)?, arguments.text(2)?];
        Ok(layout::entry(&key, &value, &comment, level(arguments, 3)).into())
    });
    filters.add_safe("jsImport", &["names", "module"], |_, arguments| {
        Ok(layout::import(&trimmed(arguments, 0)?, &arguments.text(1)?).into())
    });

    filters.insert("tsAssignment", Params::new().req("lhs").req("type").opt("indent", 16), true, |_, arguments| {
        Ok(layout::typed(&arguments.text(0)?, &arguments.text(1)?, level(arguments, 2)).into())
    });
    let parameters = Params::new().req("label").req("type").opt("indent", 8).opt("nullable", false);
    filters.insert("tsModelProperty", parameters, true, |_, arguments| {
        let nullable = arguments.boolean(3);
        Ok(layout::property(&arguments.text(0)?, &arguments.text(1)?, level(arguments, 2), nullable).into())
    });
    let parameters = Params::new().req("name").req("generics").req("tail").opt("indent", 4);
    filters.insert("tsTypeAlias", parameters, true, |_, arguments| {
        let [name, generics, tail] = [arguments.text(0)?, arguments.text(1)?, arguments.text(2)?];
        Ok(layout::alias(&name, &generics, &tail, level(arguments, 3)).into())
    });
    let parameters = Params::new().req("path").req("replacements").opt("indent", 8);
    filters.insert("tsApiPath", parameters, true, |_, arguments| {
        let replacements = arguments.array(1)?.values().map(|replacement| {
            let mut pair = replacement.as_array().into_iter().flat_map(twig_rs::Array::values);
            [text(pair.next()), text(pair.next())]
        });
        Ok(layout::path(&arguments.text(0)?, &replacements.collect::<Vec<_>>(), level(arguments, 2)).into())
    });
    let parameters = Params::new().req("prefix").req("body").opt("suffix", ";").opt("indent", 8);
    filters.insert("tsObjectStatement", parameters, true, |_, arguments| {
        let [prefix, body, suffix] = [arguments.text(0)?, arguments.text(1)?, arguments.text(2)?];
        Ok(layout::object(&prefix, layout::trim(&body), &suffix, level(arguments, 3)).into())
    });
    let parameters = Params::new().req("callee").req("argument").opt("suffix", ";").opt("indent", 12);
    filters.insert("tsCall", parameters, true, |_, arguments| {
        let [callee, argument, suffix] = [arguments.text(0)?, arguments.text(1)?, arguments.text(2)?];
        Ok(layout::call(&callee, layout::trim(&argument), &suffix, level(arguments, 3)).into())
    });
    let parameters = Params::new().req("name").req("params").req("return").opt("indent", 4).opt("suffix", ";");
    filters.insert("tsSignature", parameters, true, |_, arguments| {
        let [name, kind, suffix] = [arguments.text(0)?, arguments.text(2)?, arguments.text(4)?];
        Ok(layout::signature(&name, &trimmed(arguments, 1)?, &kind, level(arguments, 3), &suffix, 0).into())
    });
}

fn add_types(filters: &mut Filters, language: TypeScript) {
    filters.add_safe("responseDefaults", &["operation", "spec", "indent"], |api, arguments| {
        Ok(defaults::render(api, arguments.operation(0)?, level(arguments, 2)).into())
    });
    filters.add("enumExample", &["value"], move |_, arguments| Ok(language.enum_example(arguments.subject(0)?).into()));
    filters.insert(
        "getPropertyType",
        Params::new().req("value").req("context").opt("spec", Value::Null),
        false,
        move |api, arguments| {
            let subject = arguments.subject(0)?;
            Ok(match arguments.node(1)? {
                Node::Operation(operation) => language.parameter_type(subject, operation, api),
                _ => language.type_of(subject, api),
            }
            .into())
        },
    );
    let parameters = Params::new().req("property").req("spec").opt("methodName", "");
    filters.insert("getSubSchema", parameters, false, move |api, arguments| {
        Ok(language.property_type(arguments.subject(0)?, api).into())
    });
    let parameters = Params::new().req("model").req("spec").opt("skipAdditional", false);
    filters.insert("getGenerics", parameters, false, |api, arguments| {
        let generics = generics(&arguments.text(0)?, &api.specification, arguments.boolean(2));
        let generics: Vec<String> =
            generics.iter().map(|name| format!("{name} extends Models.{name} = Models.Default{name}")).collect();
        Ok(if generics.is_empty() { String::new() } else { format!("<{}>", generics.join(", ")) }.into())
    });
    filters.add("getReturn", &["operation", "spec"], move |api, arguments| {
        Ok(language.return_type(arguments.operation(0)?, api).into())
    });
    filters.insert(
        "tsArgument",
        Params::new().req("operation").opt("parameter", Value::Null),
        true,
        |api, arguments| {
            let parameters = api.parameters(arguments.operation(0)?);
            if arguments.value(1).is_null() {
                return Ok(format!("rest[{}]", parameters.len().saturating_sub(1)).into());
            }
            let Node::Parameter(parameter) = arguments.node(1)? else { return Err(arguments.invalid("a parameter")) };
            match parameters.iter().position(|candidate| candidate.name == parameter.name) {
                Some(0) => Ok("paramsOrFirst".into()),
                Some(index) => Ok(format!("rest[{}]", index - 1).into()),
                None => Err(arguments.invalid("a parameter of the operation")),
            }
        },
    );
    filters.add_safe("tsRestTuple", &["operation", "spec"], move |api, arguments| {
        Ok(language.rest(arguments.operation(0)?, api).into())
    });
    filters.add_safe("getOverloadCondition", &["operation", "spec"], move |api, arguments| {
        Ok(language.overload(arguments.operation(0)?, api).into())
    });
    filters.add("hasFileParam", &["operations"], |api, arguments| {
        let found = arguments.array(0)?.values().filter_map(Node::of).any(|node| match node {
            Node::Operation(operation) => api
                .parameters(operation)
                .iter()
                .any(|parameter| Subject::from(parameter).schema_type() == SchemaType::File),
            _ => false,
        });
        Ok(found.into())
    });
}

fn level(arguments: &Arguments, index: usize) -> usize {
    usize::try_from(arguments.integer(index)).unwrap_or_default()
}

fn text(value: Option<&Value>) -> String {
    value.and_then(|value| value.as_str().map(str::to_owned)).unwrap_or_default()
}

fn trimmed(arguments: &Arguments, index: usize) -> Result<Vec<String>> {
    let texts = arguments.texts(index)?;
    Ok(texts.iter().map(|text| layout::trim(text)).filter(|text| !text.is_empty()).map(str::to_owned).collect())
}

/// The check for a missing argument. An empty string in the path would be
/// another path, such as that of a list instead of one of its items. An
/// enumeration cannot be compared with one.
fn required_guard(parameter: &Shared<Parameter>, variable: &str, level: usize) -> String {
    let subject = Subject::from(parameter);
    let mut operands = vec![format!("typeof {variable} === 'undefined'")];
    if parameter.location == ParameterLocation::Path
        && matches!(subject.schema().kind, Kind::String(_))
        && subject.schema_type() == SchemaType::String
        && !subject.is_string_enum()
    {
        operands.push(format!("{variable} === ''"));
    }
    layout::guard(&operands, level, "||")
}

fn list_of(union: &str) -> String {
    format!("({union})[]")
}

fn is_upload(operation: &Operation) -> bool {
    operation.request_body.as_ref().is_some_and(|body| body.content.contains_key("multipart/form-data"))
}

fn object<'a>(model: &str, specification: &'a Specification) -> Option<&'a ObjectSchema> {
    match &specification.schemas.get(model)?.kind {
        Kind::Object(object) => Some(object),
        _ => None,
    }
}

fn takes_others(object: &ObjectSchema) -> bool {
    !matches!(object.additional_properties, None | Some(AdditionalProperties::Allowed(false)))
}

/// The models a model holds that take properties of the user's own, itself
/// included unless skipped. `any` takes them too, but is not generated.
fn generics(model: &str, specification: &Specification, skip: bool) -> IndexSet<String> {
    let mut found = IndexSet::new();
    add_generics(model, specification, skip, &mut IndexSet::new(), &mut found);
    found
}

fn add_generics(
    model: &str,
    specification: &Specification,
    skip: bool,
    visited: &mut IndexSet<String>,
    found: &mut IndexSet<String>,
) {
    let Some(object) = object(model, specification) else { return };
    if model == "any" || !visited.insert(model.to_owned()) {
        return;
    }
    if !skip && takes_others(object) {
        found.insert(case::pascal(model));
    }
    for model in object.properties.values().flat_map(|property| Subject::from(property).models()) {
        add_generics(&model, specification, false, visited, found);
    }
}

/// What a model passes to the generic parameters of its type.
fn other_generics(model: &str, name: &str, specification: &Specification) -> String {
    let mut generics = generics(model, specification, false);
    generics.shift_remove(name);
    if generics.is_empty() {
        String::new()
    } else {
        format!("<{}>", generics.into_iter().collect::<Vec<_>>().join(", "))
    }
}

/// A value that compiles for a number or boolean without an example: `null`
/// where it is allowed, or the default.
fn scalar_example(subject: Subject<'_>) -> String {
    let Schema { nullable, default, .. } = &**subject.schema();
    if *nullable {
        "null".to_owned()
    } else if matches!(default, Json::Bool(_) | Json::Number(_) | Json::String(_)) {
        subject::encode(default, Flags::default())
    } else if subject.schema_type() == SchemaType::Boolean {
        "false".to_owned()
    } else {
        "0".to_owned()
    }
}

fn object_example(example: &str) -> String {
    match example {
        "" | "{}" => "{}".to_owned(),
        "[]" => "[]".to_owned(),
        _ => match decode(example) {
            Some(value @ (Json::Array(_) | Json::Object(_))) => literal::example(&value, 1, 0).replace('\n', "\n    "),
            _ => example.to_owned(),
        },
    }
}

fn query_value(value: &Json) -> String {
    match value {
        Json::Array(values) => format!("[{}]", values.iter().map(query_value).collect::<Vec<_>>().join(", ")),
        Json::String(value) => {
            format!("'{}'", String::from_utf8_lossy(&string::addcslashes(value.as_bytes(), b"'\\")))
        }
        _ => subject::encode(value, Flags::PRESERVE_ZERO_FRACTION),
    }
}

fn decode(example: &str) -> Option<Json> {
    json::decode_value(example.as_bytes(), 512, Flags::default()).ok()
}
