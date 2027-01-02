use php_std::json::{self, Flags};
use serde_json::Value;

/// A query of an example that the `Query` helpers of an SDK can write.
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    /// The name of the helper.
    pub method: String,
    /// What the helper takes, in order.
    pub arguments: Vec<Argument>,
}

/// What a query helper takes.
#[derive(Debug, Clone, PartialEq)]
pub enum Argument {
    /// The queries that `and` and `or` combine.
    Queries(Vec<Query>),
    /// A value, with the name of its parameter.
    Value(&'static str, Value),
}

impl Query {
    fn parse(query: &Value) -> Option<Self> {
        let query = query.as_object()?;
        let values = match query.get("values") {
            None | Some(Value::Null) => &Vec::new(),
            Some(values) => values.as_array()?,
        };
        let scalars = values.iter().all(|value| value.is_string() || value.is_number() || value.is_boolean());
        let attribute = || {
            let attribute = query.get("attribute").filter(|value| value.as_str().is_some_and(|name| !name.is_empty()));
            attribute.cloned().map(|attribute| Argument::Value("attribute", attribute))
        };

        let method = query.get("method")?.as_str()?;
        let arguments = match method {
            "equal" | "notEqual" | "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual" if scalars => {
                let value = match values.as_slice() {
                    [] => return None,
                    [value] => value.clone(),
                    values => Value::Array(values.to_vec()),
                };
                vec![attribute()?, Argument::Value("value", value)]
            }
            "between" | "notBetween" if scalars => {
                let [start, end] = values.as_slice() else { return None };
                vec![attribute()?, Argument::Value("start", start.clone()), Argument::Value("end", end.clone())]
            }
            "isNull" | "isNotNull" => vec![attribute()?],
            "and" | "or" if !values.is_empty() => {
                vec![Argument::Queries(values.iter().map(Self::parse).collect::<Option<_>>()?)]
            }
            _ => return None,
        };
        Some(Self { method: method.to_owned(), arguments })
    }
}

/// The queries of an example, such as
/// `["{\"method\":\"equal\",\"attribute\":\"name\",\"values\":[\"a\"]}"]`, or
/// nothing when it holds anything else.
pub fn parse(example: &str) -> Option<Vec<Query>> {
    match decode(example)? {
        Value::Array(items) if !items.is_empty() => {
            items.iter().map(|item| Query::parse(&decode(item.as_str()?)?)).collect()
        }
        _ => None,
    }
}

fn decode(json: &str) -> Option<Value> {
    json::decode_value(json.as_bytes(), 512, Flags::default()).ok()
}
