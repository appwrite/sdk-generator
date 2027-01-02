use php_std::json::{self, Flags};
use serde_json::{Map, Value};

/// Whether an example is a list of query strings, such as
/// `["{\"method\":\"equal\",\"attribute\":\"name\",\"values\":[\"a\"]}"]`, that
/// the query helpers of an SDK can all write.
pub fn is_list(example: &str) -> bool {
    match decode(example) {
        Some(Value::Array(items)) => {
            !items.is_empty() && items.iter().all(|item| item.as_str().and_then(decode).as_ref().is_some_and(is_query))
        }
        _ => false,
    }
}

fn decode(json: &str) -> Option<Value> {
    json::decode_value(json.as_bytes(), 512, Flags::default()).ok()
}

fn is_query(query: &Value) -> bool {
    let Value::Object(query) = query else { return false };
    let empty = Vec::new();
    let values = match query.get("values") {
        None | Some(Value::Null) => &empty,
        Some(Value::Array(values)) => values,
        Some(_) => return false,
    };
    let scalars = values.iter().all(|value| value.is_string() || value.is_number() || value.is_boolean());

    match query.get("method").and_then(Value::as_str) {
        Some("equal" | "notEqual" | "lessThan" | "lessThanEqual" | "greaterThan" | "greaterThanEqual") => {
            has_attribute(query) && !values.is_empty() && scalars
        }
        Some("between" | "notBetween") => has_attribute(query) && values.len() == 2 && scalars,
        Some("isNull" | "isNotNull") => has_attribute(query),
        Some("and" | "or") => !values.is_empty() && values.iter().all(is_query),
        _ => false,
    }
}

fn has_attribute(query: &Map<String, Value>) -> bool {
    query.get("attribute").and_then(Value::as_str).is_some_and(|attribute| !attribute.is_empty())
}
