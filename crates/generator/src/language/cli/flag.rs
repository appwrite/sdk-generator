//! The flags of a command. Their names are public: a change breaks scripts.

use utopia_openapi::model::{Parameter, Shared, Tag};

use super::call;
use crate::{SchemaType, Subject, case};

/// Names that get a prefix as a flag. They are the keywords of the language
/// the command line was written in before, and stay as they were released.
const RESERVED: &[&str] = &[
    "default",
    "class",
    "function",
    "switch",
    "case",
    "break",
    "continue",
    "return",
    "if",
    "else",
    "for",
    "while",
    "do",
    "try",
    "catch",
    "throw",
    "new",
    "delete",
    "typeof",
    "void",
    "this",
    "in",
    "instanceof",
    "var",
    "let",
    "const",
    "true",
    "false",
    "null",
    "private",
];

/// Names a variable in Go cannot have. A predeclared one is allowed, but the
/// body of a command calls `len`, `make` and others.
const IDENTIFIERS: &[&str] = &[
    "break",
    "case",
    "chan",
    "const",
    "continue",
    "default",
    "defer",
    "else",
    "fallthrough",
    "for",
    "func",
    "go",
    "goto",
    "if",
    "import",
    "interface",
    "map",
    "package",
    "range",
    "return",
    "select",
    "struct",
    "switch",
    "type",
    "var",
    "any",
    "append",
    "bool",
    "byte",
    "cap",
    "clear",
    "close",
    "complex",
    "copy",
    "delete",
    "error",
    "false",
    "float32",
    "float64",
    "int",
    "int8",
    "int16",
    "int32",
    "int64",
    "len",
    "make",
    "max",
    "min",
    "new",
    "nil",
    "panic",
    "print",
    "println",
    "real",
    "recover",
    "rune",
    "string",
    "true",
    "uint",
    "uint8",
    "uint16",
    "uint32",
    "uint64",
    "uintptr",
];

/// What a flag takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Nothing, or a boolean.
    Bool,
    /// A number.
    Float64,
    /// An integer.
    Int,
    /// A string, the path of a file or an object as JSON.
    String,
    /// One item of a list. The flag is repeated for the others.
    StringArray,
}

impl Kind {
    /// What the flag of a parameter takes.
    pub fn of(subject: Subject<'_>) -> Self {
        match subject.schema_type() {
            SchemaType::Array => Self::StringArray,
            SchemaType::Boolean => Self::Bool,
            SchemaType::Integer => Self::Int,
            SchemaType::Number => Self::Float64,
            SchemaType::File | SchemaType::Object | SchemaType::String => Self::String,
        }
    }

    /// The name of the pflag function that registers it, without `Var`.
    pub fn register(self) -> &'static str {
        match self {
            Self::Bool => "Bool",
            Self::Float64 => "Float64",
            Self::Int => "Int",
            Self::String => "String",
            Self::StringArray => "StringArray",
        }
    }

    /// The type of its variable.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Bool => "bool",
            Self::Float64 => "float64",
            Self::Int => "int",
            Self::String => "string",
            Self::StringArray => "[]string",
        }
    }
}

/// The flag of a parameter.
pub struct Flag {
    /// Its name, without the hyphens before it.
    pub name: String,
    /// The variable that holds its value.
    pub variable: String,
    /// What it takes.
    pub kind: Kind,
    /// Whether it must be set.
    pub required: bool,
}

impl Flag {
    /// The flag of a parameter of a service.
    pub fn new(parameter: &Shared<Parameter>, service: &Tag) -> Self {
        let name = name(&parameter.name);
        Self {
            variable: variable(&name, service),
            name,
            kind: Kind::of(parameter.into()),
            required: parameter.required,
        }
    }
}

/// The name of the flag of a parameter.
pub fn name(parameter: &str) -> String {
    let prefix = if RESERVED.contains(&case::lower(parameter).as_str()) { "x" } else { "" };
    format!("{prefix}{}", case::kebab(parameter))
}

/// The package of the service is imported where the variable is, so the
/// variable cannot have its name either.
fn variable(flag: &str, service: &Tag) -> String {
    let words: String = flag.split('-').map(case::upper_first).collect();
    let variable = case::lower_first(&words);
    if IDENTIFIERS.contains(&variable.as_str()) || variable == call::package(&service.name) {
        format!("{variable}Arg")
    } else {
        variable
    }
}

/// The parameter that takes queries.
pub fn queries(parameters: &[Shared<Parameter>]) -> Option<&Shared<Parameter>> {
    parameters
        .iter()
        .find(|parameter| parameter.name == "queries" && Kind::of((*parameter).into()) == Kind::StringArray)
}

/// The flags that write the common queries, in place of JSON.
pub struct QueryFlags {
    /// Whether the method takes queries at all.
    pub raw: bool,
    /// `--filter`, `--where`, the sort flags and the cursor flags.
    pub filtering: bool,
    /// `--limit` and `--offset`.
    pub pagination: bool,
    /// `--select`.
    pub select: bool,
}

impl QueryFlags {
    /// The flags of a method. A parameter of the method keeps its name, so a
    /// flag with the same name is left out with those of its group.
    pub fn of(method: &str, parameters: &[Shared<Parameter>]) -> Self {
        let Some(queries) = queries(parameters) else {
            return Self { raw: false, filtering: false, pagination: false, select: false };
        };
        let free = |names: &[&str]| !parameters.iter().any(|parameter| names.contains(&parameter.name.as_str()));
        let pages = case::lower(&queries.description).contains("only supported methods are limit and offset");
        let single = matches!(method, "getDocument" | "getRow");
        Self {
            raw: true,
            filtering: !pages
                && !single
                && free(&["filter", "where", "sortAsc", "sortDesc", "cursorAfter", "cursorBefore"]),
            pagination: !single && free(&["limit", "offset"]),
            select: (single || matches!(method, "listDocuments" | "listRows" | "createQuery")) && free(&["select"]),
        }
    }
}
