//! How a command calls a method of the SDK in Go.

use php_std::value;
use utopia_openapi::model::{Operation, Parameter, Shared, Tag};

use super::{
    command,
    flag::{Flag, Kind},
};
use crate::{Api, Endpoint, case, extension::Extended, language::go, node};

/// What a command does to call a method. The SDK takes required parameters in
/// order and the others as options.
pub struct Plan {
    /// The package of the service.
    pub package: String,
    /// What is decoded before the call.
    pub decodes: Vec<Decode>,
    /// The required arguments.
    pub required: Vec<String>,
    /// The options.
    pub optional: Vec<Setter>,
}

/// A statement that decodes what a flag holds, which fails on bad input.
pub struct Decode {
    /// The variable with the result.
    pub variable: String,
    /// What the helper takes.
    pub source: String,
    /// The helper.
    pub helper: String,
    /// The function to call once the result is no longer needed.
    pub cleanup: Option<String>,
}

/// An option of a method.
pub struct Setter {
    /// The flag that sets it.
    pub flag: String,
    /// The method of the service that makes it.
    pub setter: String,
    /// What it is set to.
    pub expression: String,
}

impl Plan {
    /// The call to a method of a service.
    pub fn new(api: &Api, method: &Operation, service: &Tag) -> Self {
        let name = case::pascal(&method.method_name());
        let mut plan =
            Self { package: package(&service.name), decodes: Vec::new(), required: Vec::new(), optional: Vec::new() };
        for parameter in api.parameters(method) {
            let flag = Flag::new(&parameter, service);
            let expression = match convert(&parameter, &flag, method, service) {
                Conversion::Expression(expression) => expression,
                Conversion::Decode(decode) => {
                    let variable = decode.variable.clone();
                    plan.decodes.push(decode);
                    variable
                }
            };
            if flag.required {
                plan.required.push(expression);
            } else {
                let setter = format!("With{name}{}", case::pascal(&parameter.name));
                plan.optional.push(Setter { flag: flag.name, setter, expression });
            }
        }
        plan
    }

    /// Whether the call names a model.
    pub fn uses_models(&self) -> bool {
        self.decodes.iter().any(|decode| decode.helper.contains("models."))
    }
}

enum Conversion {
    Decode(Decode),
    Expression(String),
}

/// What turns the value of a flag into the type the SDK declares.
fn convert(parameter: &Shared<Parameter>, flag: &Flag, method: &Operation, service: &Tag) -> Conversion {
    let Flag { name, variable, kind, .. } = flag;
    let decode = |suffix: &str, source: String, helper: String| {
        Conversion::Decode(Decode { variable: format!("{variable}{suffix}"), source, helper, cleanup: None })
    };

    let declared = go::type_name(parameter.into());
    match (declared.as_str(), kind) {
        ("interface{}", _) if command::is_graphql_input(parameter, method, service) => {
            decode("Value", variable.clone(), "GraphQLRequest".to_owned())
        }
        ("interface{}", Kind::String) => decode("Value", variable.clone(), "JSONObject".to_owned()),
        ("file.InputFile", _) if is_packaged(method) => Conversion::Decode(Decode {
            variable: format!("{variable}File"),
            source: variable.clone(),
            helper: "DeploymentInputFile".to_owned(),
            cleanup: Some(format!("{variable}FileCleanup")),
        }),
        ("file.InputFile", _) => decode("File", variable.clone(), "InputFile".to_owned()),
        ("[]string", Kind::StringArray) => Conversion::Expression(format!("app.StringSlice({variable})")),
        ("int", Kind::Float64) | ("float64", Kind::Int) => Conversion::Expression(format!("{declared}({variable})")),
        (model, Kind::String) if model.starts_with("models.") => {
            decode("Decoded", format!("cmd, \"{name}\", {variable}"), format!("DecodeFlag[{model}]"))
        }
        (list, Kind::StringArray) => match list.strip_prefix("[]") {
            Some(item) => decode("Decoded", variable.clone(), format!("DecodeSlice[{item}]")),
            None => Conversion::Expression(variable.clone()),
        },
        _ => Conversion::Expression(variable.clone()),
    }
}

/// Whether a method takes the code of a deployment, which the command packs.
fn is_packaged(method: &Operation) -> bool {
    method
        .extensions
        .appwrite("packaging")
        .is_some_and(|packaging| value::truthy(&node::to_json(&node::json(packaging))))
}

/// The package of a service in the SDK, such as `tablesdb` for `tablesDB`.
pub fn package(service: &str) -> String {
    case::lower(&service.replace(|character: char| !character.is_ascii_alphanumeric(), ""))
}

/// A string literal. JSON would escape what Go does not.
pub fn string(value: &str) -> String {
    let mut literal = String::from("\"");
    for character in value.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '"' => literal.push_str("\\\""),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            '\0'..='\u{1f}' | '\u{7f}' => literal.push_str(&format!("\\x{:02x}", u32::from(character))),
            _ => literal.push(character),
        }
    }
    literal.push('"');
    literal
}
