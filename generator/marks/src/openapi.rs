//! What is particular to the `OpenAPI` document that the plugin of Smithy writes.

use openapi_mcp_contract::{Document, Problem, Source};
use serde_json::Value;

const WRITE_ANEW: &str =
    "run `smithy build` again and give the file that its plugin openapi writes.";
const SET_VERSION: &str =
    "set \"version\" to \"3.1.0\" for the plugin openapi in smithy-build.json.";

/// Reads the document.
pub fn read(source: Source<'_>) -> Result<Document, Problem> {
    Document::read(source, WRITE_ANEW, SET_VERSION)
}

/// Writes a reference with a default, which the plugin gives as `allOf` of the two,
/// as a reference with the default beside it. Generators take the first for a type
/// of its own, or lose the default.
pub fn unfold(document: &mut Document, place: &str) {
    let Some(holder) = document.object_mut(place) else {
        return;
    };
    let Some([Value::Object(reference), Value::Object(beside)]) = holder
        .get("allOf")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    else {
        return;
    };
    if !reference.contains_key("$ref") || beside.contains_key("$ref") {
        return;
    }
    let mut whole = reference.clone();
    whole.extend(beside.clone());
    holder.remove("allOf");
    whole.append(holder);
    *holder = whole;
}

#[cfg(test)]
mod tests {
    use openapi_mcp_contract::Document;
    use serde_json::json;

    use super::unfold;

    #[test]
    fn only_a_reference_with_words_beside_it_is_unfolded() {
        for (written, unfolded) in [
            (
                json!({ "allOf": [{ "$ref": "#/a" }, { "default": 1 }], "title": "t" }),
                json!({ "$ref": "#/a", "default": 1, "title": "t" }),
            ),
            (
                json!({ "allOf": [{ "$ref": "#/a" }, { "$ref": "#/b" }] }),
                json!({ "allOf": [{ "$ref": "#/a" }, { "$ref": "#/b" }] }),
            ),
            (
                json!({ "allOf": [{ "type": "string" }, { "default": 1 }] }),
                json!({ "allOf": [{ "type": "string" }, { "default": 1 }] }),
            ),
        ] {
            let mut document = Document::from(written);
            unfold(&mut document, "");
            assert_eq!(document.at(""), Some(&unfolded));
        }
    }
}
