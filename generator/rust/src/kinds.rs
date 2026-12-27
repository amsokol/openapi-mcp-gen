//! Which types of JSON the values of a schema can have, and whether the code can hold them.

use std::collections::BTreeSet;

use openapi_mcp_contract::{Document, Report, below};
use serde_json::Value;

use crate::calls::{Call, Part, inner};
use crate::code::{Code, name};

/// The types of JSON.
const KINDS: [&str; 7] = [
    "array", "boolean", "integer", "null", "number", "object", "string",
];

/// Tells of parameters whose schema allows other values than their type can hold.
/// openapi-to-rust looks at the `type` of a schema alone.
pub fn mistaken(document: &Document, code: &Code, calls: &[Call<'_>], report: &mut Report) {
    for argument in calls.iter().flat_map(|call| &call.arguments) {
        let kind = inner(argument.kind);
        let Part::Parameter(parameter) = argument.part else {
            continue;
        };
        if code.own(kind).is_some() {
            continue;
        }
        let (taken, right): (_, &[&str]) = match name(kind).as_deref() {
            Some("String") => ("a text", &["string"]),
            Some("bool") => ("true or false", &["boolean"]),
            Some("f32" | "f64") => ("a number", &["integer", "number"]),
            Some("i8" | "i16" | "i32" | "i64" | "u8" | "u16" | "u32" | "u64") => {
                ("a whole number", &["integer"])
            }
            _ => continue,
        };
        let mut kinds = kinds(document, &parameter.schema, &mut Vec::new());
        kinds.remove("null");
        if kinds.is_empty() || !kinds.iter().all(|kind| right.contains(kind)) {
            report.add(
                &parameter.place,
                format!("openapi-to-rust takes this parameter for {taken}, and its schema does not say that it is one."),
                "write in the schema itself the `type` that all values have.",
            );
        }
    }
}

/// The types that the values of a schema can have.
fn kinds(document: &Document, schema: &str, seen: &mut Vec<String>) -> BTreeSet<&'static str> {
    let mut left = BTreeSet::from(KINDS);
    // One that leads to itself says nothing more.
    if seen.iter().any(|place| place == schema) {
        return left;
    }
    seen.push(schema.to_owned());
    for place in document.chain(schema) {
        let at = |key: &str| document.at(&below(&place, key));
        let mut narrow = |kinds: &[&str]| left.retain(|kind| kinds.contains(kind));
        match at("type") {
            Some(Value::String(kind)) => narrow(&[kind]),
            Some(Value::Array(kinds)) => {
                narrow(&kinds.iter().filter_map(Value::as_str).collect::<Vec<_>>());
            }
            _ => {}
        }
        if let Some(Value::Array(values)) = at("enum") {
            narrow(&values.iter().map(kind_of).collect::<Vec<_>>());
        }
        if let Some(value) = at("const") {
            narrow(&[kind_of(value)]);
        }
        for part in document.items(&below(&place, "allOf")) {
            narrow(&Vec::from_iter(kinds(document, &part, seen)));
        }
        for key in ["anyOf", "oneOf"] {
            let parts = document.items(&below(&place, key));
            if !parts.is_empty() {
                let each = parts.iter().flat_map(|part| kinds(document, part, seen));
                narrow(&each.collect::<Vec<_>>());
            }
        }
    }
    seen.pop();
    left
}

/// The type of a value.
fn kind_of(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(number) if number.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}
