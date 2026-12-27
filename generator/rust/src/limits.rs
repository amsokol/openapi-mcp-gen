//! Whether a request is held against all that the document demands of it. openapi-to-rust
//! leaves out in silence what its check cannot do.

use openapi_mcp_contract::{Report, below};
use serde_json::Value;
use syn::{Expr, ExprLit, Item, Lit};

use crate::code::{Files, Numbered, Unknown, VALIDATION, parsed};

/// What does not limit the values of a schema.
const WORDS: [&str; 12] = [
    "$comment",
    "default",
    "deprecated",
    "description",
    "discriminator",
    "example",
    "examples",
    "externalDocs",
    "readOnly",
    "title",
    "writeOnly",
    "xml",
];

/// A limit that is not looked at.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Lost {
    /// The place of the schema.
    place: String,
    limit: Limit,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Limit {
    /// The key says something that is left out.
    Key(String),
    /// An expression that a text or a name has to match.
    Pattern(String),
}

/// Finds the limits that are left out of the check of the requests.
///
/// # Errors
///
/// What is written otherwise than this program knows.
pub fn lost(files: &Files, numbered: &Numbered) -> Result<Vec<Lost>, Unknown> {
    let mut items = parsed(files, VALIDATION)?.items.into_iter();
    let schema = items.find_map(|item| match item {
        Item::Const(item) if item.ident == "VALIDATION_SCHEMA" => match *item.expr {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => serde_json::from_str::<Value>(&text.value()).ok(),
            _ => None,
        },
        _ => None,
    });
    let schema = schema.ok_or_else(|| format!("{VALIDATION} holds no schema of the requests"))?;
    let mut lost = Vec::new();
    let mut left = vec![&schema];
    while let Some(value) = left.pop() {
        match value {
            Value::Array(items) => left.extend(items),
            Value::Object(members) => {
                left.extend(members.values());
                let words = members.get("description").and_then(Value::as_str);
                if let Some(place) = words.and_then(|words| numbered.place_of(words)) {
                    lost.extend(compared(numbered, place, value));
                }
            }
            _ => {}
        }
    }
    lost.sort();
    lost.dedup();
    Ok(lost)
}

/// What a schema of the document has and that of the check has not.
fn compared(numbered: &Numbered, place: &str, checked: &Value) -> Vec<Lost> {
    let document = &numbered.document;
    let mut limits = Vec::new();
    let mut patterns = Vec::new();
    for key in document.keys(place) {
        let kept = checked.get(&key);
        match key.as_str() {
            "pattern" => {
                patterns.push((document.text(place, "pattern").to_owned(), kept.is_some()));
            }
            "patternProperties" => {
                let names = document.keys(&below(place, &key));
                let kept = kept.and_then(Value::as_object);
                // A name that it does not take becomes one that takes all.
                let is_kept = kept.is_some_and(|kept| {
                    kept.len() == names.len()
                        && kept.contains_key(".*") == names.iter().any(|name| name == ".*")
                });
                patterns.extend(names.into_iter().map(|name| (name, is_kept)));
            }
            name if WORDS.contains(&name) => {}
            _ if kept.is_none() => limits.push(Limit::Key(key)),
            _ => {}
        }
    }
    // The tools read the pattern as it stands in the document.
    patterns.retain(|(pattern, is_kept)| !is_kept || !is_taken(pattern));
    // When one is left out the others are, too: only it is told of, if it can be known.
    if patterns.iter().any(|(pattern, _)| !is_taken(pattern)) {
        patterns.retain(|(pattern, _)| !is_taken(pattern));
    }
    limits.extend(
        patterns
            .into_iter()
            .map(|(pattern, _)| Limit::Pattern(pattern)),
    );
    let limits = limits.into_iter();
    limits
        .map(|limit| Lost {
            place: place.to_owned(),
            limit,
        })
        .collect()
}

/// Whether the check of a program can be built with a pattern. It is asked as `jsonschema`
/// does it there: with one that is not taken no request at all would be answered.
fn is_taken(pattern: &str) -> bool {
    let pattern = jsonschema_regex::to_rust_regex(pattern);
    pattern.is_ok_and(|pattern| regex::Regex::new(&pattern).is_ok())
}

/// Tells of the limits that nothing would check.
pub fn unchecked(lost: &[Lost], report: &mut Report) {
    for Lost { place, limit } in lost {
        match limit {
            Limit::Key(key) => report.add(
                place,
                format!("openapi-to-rust leaves out the key `{key}`, and nothing would check it."),
                "take it out, and say in the description what it demands.",
            ),
            Limit::Pattern(pattern) => report.add(
                place,
                format!("Rust does not take the pattern `{pattern}`, and nothing would check it."),
                "write a simpler one, without looking ahead or back and without references to a group.",
            ),
        }
    }
}
