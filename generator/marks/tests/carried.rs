//! The contract of `tests/carried` has marks, words and defaults in every place that has
//! them. `carried.json` says what has to be written into the document of the plugin, and
//! nothing else may be.

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;

use openapi_mcp_contract::Source;
use serde_json::{Map, Value};
use smithy_openapi_marks::complete;

fn text(file: &str) -> io::Result<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/carried");
    fs::read_to_string(folder.join(file))
}

fn whole() -> Result<String, Box<dyn Error>> {
    let model = Source {
        name: "model.json",
        text: &text("model.json")?,
    };
    let openapi = Source {
        name: "openapi.json",
        text: &text("openapi.json")?,
    };
    let constant = "example.library#code=code".parse()?;
    Ok(complete(
        model,
        openapi,
        "example.library#Library",
        &[constant],
    )?)
}

#[test]
fn all_that_the_plugin_leaves_out_is_carried_and_no_more() {
    let mut expected: Value = serde_json::from_str(&text("openapi.json").unwrap()).unwrap();
    let carried: Map<String, Value> = serde_json::from_str(&text("carried.json").unwrap()).unwrap();
    for (place, added) in &carried {
        let object = expected.pointer_mut(place).and_then(Value::as_object_mut);
        let object = object.unwrap_or_else(|| panic!("the plugin writes no {place}"));
        for (key, value) in added.as_object().unwrap() {
            // `null` stands for a key that has to go.
            if value.is_null() {
                assert!(object.remove(key).is_some(), "{place} has no {key}");
            } else {
                let before = object.insert(key.clone(), value.clone());
                assert_ne!(before.as_ref(), Some(value), "{place} has {key} already");
            }
        }
    }
    let written: Value = serde_json::from_str(&whole().unwrap()).unwrap();
    let mut differences = Vec::new();
    compare("", &expected, &written, &mut differences);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// `carried.json` is written by hand and may itself forget a place.
#[test]
fn every_word_of_the_contract_is_in_the_document() {
    let (contract, whole) = (text("contract.smithy").unwrap(), whole().unwrap());
    let mut count = 0;
    for line in contract.lines().map(str::trim) {
        let word = ["/// says: ", "@title(\"", "@mark(\"", "@shown(\""]
            .iter()
            .find_map(|start| line.strip_prefix(start));
        let Some(word) = word.map(|word| word.trim_end_matches("\")")) else {
            continue;
        };
        count += 1;
        let key = match line.split_once('(').map(|(name, _)| name) {
            Some("@mark") => "\"x-mark\": \"",
            Some("@shown") => "\"x-shown\": \"",
            Some("@title") => "\"",
            _ => "\"description\": \"says: ",
        };
        assert!(whole.contains(&format!("{key}{word}\"")), "{line}");
    }
    assert!(count > 90, "only {count} words were looked for");
}

/// Gathers the places where the two are not the same.
fn compare(place: &str, expected: &Value, written: &Value, differences: &mut Vec<String>) {
    match (expected, written) {
        (Value::Object(expected), Value::Object(written)) => {
            let new = written.keys().filter(|key| !expected.contains_key(*key));
            for key in expected.keys().chain(new) {
                let key_place = format!("{place}/{}", key.replace('~', "~0").replace('/', "~1"));
                match (expected.get(key), written.get(key)) {
                    (Some(expected), Some(written)) => {
                        compare(&key_place, expected, written, differences);
                    }
                    (Some(expected), None) => {
                        differences.push(format!("lost {key_place}: {expected}"));
                    }
                    (_, written) => differences.push(format!("too much {key_place}: {written:?}")),
                }
            }
        }
        (Value::Array(expected), Value::Array(written)) if expected.len() == written.len() => {
            for (index, (expected, written)) in expected.iter().zip(written).enumerate() {
                compare(&format!("{place}/{index}"), expected, written, differences);
            }
        }
        _ if expected == written => {}
        _ => differences.push(format!("{place}: expected {expected}, written {written}")),
    }
}
