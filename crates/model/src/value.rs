//! Attribute values between stored JSON and canvist (DRE-FORMAT-1.3).
//!
//! A whole number is an integer and any other number a float, so a value reads and writes back
//! as the same JSON. canvist keeps a nested object's keys sorted, so a nested object is written
//! with its keys in that order.

use std::sync::Arc;

use canvist::model::{Attrs, Value};
use serde_json::{Map, Number, Value as Json};

/// The canvist value of a stored JSON value.
pub fn from_json(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(flag) => Value::Bool(*flag),
        Json::Number(number) => number
            .as_i64()
            .map_or_else(|| Value::Float(number.as_f64().unwrap_or(0.0)), Value::Int),
        Json::String(text) => Value::String(Arc::from(text.as_str())),
        Json::Array(items) => Value::Array(items.iter().map(from_json).collect()),
        Json::Object(map) => Value::Map(Arc::new(attrs_from_json(map))),
    }
}

/// The canvist attributes of a stored JSON object.
pub fn attrs_from_json(map: &Map<String, Json>) -> Attrs {
    let mut attrs = Attrs::new();
    for (key, value) in map {
        attrs.set(key, from_json(value));
    }
    attrs
}

/// The stored JSON of a canvist value.
pub fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(flag) => Json::Bool(*flag),
        Value::Int(number) => Json::Number(Number::from(*number)),
        Value::Float(number) => Number::from_f64(*number).map_or(Json::Null, Json::Number),
        Value::String(text) => Json::String(text.to_string()),
        Value::Array(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Map(attrs) => Json::Object(attrs_to_json(attrs)),
    }
}

/// The stored JSON object of canvist attributes, in their (sorted) order.
pub fn attrs_to_json(attrs: &Attrs) -> Map<String, Json> {
    attrs
        .iter()
        .map(|(key, value)| (key.to_owned(), to_json(value)))
        .collect()
}
