//! The defaults that a request can need and that no type of the code has a place for.

use std::collections::BTreeSet;

use openapi_mcp_contract::{Document, Report, below, key};
use serde_json::Value;

use crate::calls::Call;
use crate::code::{Code, Form, is_option};

/// The place and the value of the default of a schema. What stands beside a reference goes
/// before what the reference leads to, and the schemas of an `allOf` have to agree.
pub fn default<'a>(document: &'a Document, schema: &str) -> Option<(String, &'a Value)> {
    said(document, schema, &mut BTreeSet::new()).filter(|(_, value)| !value.is_null())
}

fn said<'a>(
    document: &'a Document,
    schema: &str,
    seen: &mut BTreeSet<String>,
) -> Option<(String, &'a Value)> {
    for place in document.chain(schema) {
        if !seen.insert(place.clone()) {
            return None;
        }
        if let Some(value) = document.at(&below(&place, "default")) {
            return Some((place, value));
        }
        let parts = document.items(&below(&place, "allOf")).into_iter();
        let mut parts = parts.filter_map(|part| said(document, &part, seen));
        if let Some(first) = parts.next() {
            return parts.all(|(_, value)| value == first.1).then_some(first);
        }
    }
    None
}

/// Tells of the defaults that a caller may count on and that nothing puts in. `types` are
/// those that a request can hold.
pub fn lost(
    document: &Document,
    code: &Code,
    types: &BTreeSet<String>,
    calls: &[Call<'_>],
    report: &mut Report,
) {
    let mut settled = BTreeSet::new();
    let mut settle = |schema: &str, may_be_left_out: bool| {
        if !may_be_left_out || default(document, schema).is_some() {
            settled.extend(said_of(document, schema));
        }
    };
    for name in types {
        if let Some(Form::Struct(fields)) = code.types.get(name).map(|shape| &shape.form) {
            for field in fields.iter().filter(|field| !field.rest) {
                if let Some(place) = &field.place {
                    settle(place, is_option(&field.kind));
                }
            }
        }
    }
    let mut left = Vec::new();
    for argument in calls.iter().flat_map(|call| &call.arguments) {
        if let Some(schema) = argument.part.schema() {
            settle(schema, is_option(argument.kind));
            left.push((schema.to_owned(), is_option(argument.kind)));
        }
    }

    let mut seen = BTreeSet::new();
    while let Some((schema, may_be_left_out)) = left.pop() {
        for place in document.chain(&schema) {
            if !seen.insert((place.clone(), may_be_left_out)) {
                break;
            }
            let value = document.at(&below(&place, "default"));
            if let Some(value) = value.filter(|value| !value.is_null())
                && may_be_left_out
                && !settled.contains(&place)
            {
                report.add(
                    &place,
                    format!("The default {value} stands where this program cannot put it in."),
                    "take it out, and say in the description what is done without the value.",
                );
            }
            left.extend(inside(document, &place, may_be_left_out));
        }
    }
}

/// The places that say something of one value: a schema, what it refers to and what stands
/// in its `allOf`.
pub fn said_of(document: &Document, schema: &str) -> BTreeSet<String> {
    let mut places = BTreeSet::new();
    let mut left = vec![schema.to_owned()];
    while let Some(schema) = left.pop() {
        for place in document.chain(&schema) {
            if places.insert(place.clone()) {
                left.extend(document.items(&below(&place, "allOf")));
            }
        }
    }
    places
}

/// The schemas inside of another, and whether the value of each may be left out. Only those
/// that are there: each is looked into in its turn.
fn inside(document: &Document, place: &str, may_be_left_out: bool) -> Vec<(String, bool)> {
    let one = |key: &&str| document.find(place, key);
    let each = |key: &str| {
        let holder = below(place, key);
        let names = document.keys(&holder).into_iter();
        names.map(|name| below(&holder, &name)).collect::<Vec<_>>()
    };
    let items = |key: &str| document.items(&below(place, key));
    // They speak of the same value.
    let mut same: Vec<String> = ["else", "then"].iter().filter_map(one).collect();
    same.extend(each("dependentSchemas"));
    for key in ["allOf", "anyOf", "oneOf"] {
        same.extend(items(key));
    }
    // They speak of values that are there.
    let there = [
        "additionalProperties",
        "contains",
        "items",
        "unevaluatedItems",
        "unevaluatedProperties",
    ];
    let mut there: Vec<String> = there.iter().filter_map(one).collect();
    there.extend(each("patternProperties"));
    there.extend(items("prefixItems"));

    let required = document.at(&below(place, "required"));
    let required = required.and_then(Value::as_array);
    let is_required = |member: &str| {
        let name = key(member);
        required.is_some_and(|names| names.iter().any(|other| *other == name))
    };
    let members = each("properties").into_iter();
    let members = members.map(|member| {
        let may_be_left_out = !is_required(&member);
        (member, may_be_left_out)
    });
    let same = same.into_iter().map(|place| (place, may_be_left_out));
    let there = there.into_iter().map(|place| (place, false));
    members.chain(same).chain(there).collect()
}
