//! The `OpenAPI` document that is completed, and ways to a part of it.

use openapi_mcp_contract::{Problem, Source, object};
use serde_json::ser::PrettyFormatter;
use serde_json::{Map, Serializer, Value, json};

use serde::Serialize;

const WRITE_ANEW: &str =
    "run `smithy build` again and give the file that its plugin openapi writes.";

/// The document. A place in it is a JSON pointer.
#[derive(Debug)]
pub struct Document {
    root: Value,
}

/// The place of a key below another place.
pub fn below(place: &str, key: &str) -> String {
    format!("{place}/{}", key.replace('~', "~0").replace('/', "~1"))
}

impl Document {
    /// Reads the document.
    ///
    /// # Errors
    ///
    /// The [`Problem`] that it is no whole JSON or not of version 3.1.
    pub fn read(source: Source<'_>) -> Result<Self, Problem> {
        let root = object(source, "OpenAPI document", WRITE_ANEW)?;
        let version = root.get("openapi").and_then(Value::as_str);
        // Before 3.1 nothing may stand beside a reference, and marks have to.
        if !version.is_some_and(|version| version.starts_with("3.1.")) {
            return Err(Problem::new(
                source.name,
                "The document is not in version 3.1 of OpenAPI.",
                "set \"version\" to \"3.1.0\" for the plugin openapi in smithy-build.json.",
            ));
        }
        Ok(Self {
            root: Value::Object(root),
        })
    }

    /// What stands at the place.
    pub fn at(&self, place: &str) -> Option<&Value> {
        self.root.pointer(place)
    }

    /// The place of the key below another, when there is something.
    pub fn find(&self, place: &str, key: &str) -> Option<String> {
        let place = below(place, key);
        self.at(&place).is_some().then_some(place)
    }

    /// The keys of the object at the place.
    pub fn keys(&self, place: &str) -> Vec<String> {
        let object = self.at(place).and_then(Value::as_object);
        object.into_iter().flat_map(Map::keys).cloned().collect()
    }

    /// The places of the items of the array at the place.
    pub fn items(&self, place: &str) -> Vec<String> {
        let count = self.at(place).and_then(Value::as_array).map_or(0, Vec::len);
        (0..count)
            .map(|index| below(place, &index.to_string()))
            .collect()
    }

    /// The text under a key of the object at the place, empty when there is none.
    pub fn text(&self, place: &str, key: &str) -> &str {
        let value = self.at(place).and_then(|object| object.get(key));
        value.and_then(Value::as_str).unwrap_or_default()
    }

    /// Writes a value under a key of the object at the place. `false` when there is no
    /// object to write into.
    pub fn set(&mut self, place: &str, key: &str, value: Value) -> bool {
        let object = self.root.pointer_mut(place).and_then(Value::as_object_mut);
        object.is_some_and(|object| {
            object.insert(key.to_owned(), value);
            true
        })
    }

    /// Takes a key out of the object at the place.
    pub fn remove(&mut self, place: &str, key: &str) {
        let object = self.root.pointer_mut(place).and_then(Value::as_object_mut);
        if let Some(object) = object {
            object.remove(key);
        }
    }

    /// The place of an object under a key, made empty when it is not there.
    pub fn object_at(&mut self, place: &str, key: &str) -> String {
        let inner = below(place, key);
        if self.at(&inner).is_none() {
            self.set(place, key, json!({}));
        }
        inner
    }

    /// The place that the reference at the place leads to, or the place itself.
    pub fn resolve(&self, place: &str) -> String {
        match self.text(place, "$ref").strip_prefix('#') {
            Some(target) => target.to_owned(),
            None => place.to_owned(),
        }
    }

    /// Writes a reference with a default, which the plugin gives as `allOf` of the two,
    /// as a reference with the default beside it. Generators take the first for a type
    /// of its own, or lose the default.
    pub fn unfold(&mut self, place: &str) {
        let Some(Value::Object(holder)) = self.root.pointer_mut(place) else {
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

    /// The text of the document, its keys by the alphabet.
    ///
    /// # Errors
    ///
    /// None that is known: every value came from JSON.
    pub fn write(&self) -> serde_json::Result<String> {
        let mut bytes = Vec::new();
        let formatter = PrettyFormatter::with_indent(b"    ");
        self.root
            .serialize(&mut Serializer::with_formatter(&mut bytes, formatter))?;
        bytes.push(b'\n');
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Document, below};

    #[test]
    fn a_key_is_a_part_of_a_pointer_whatever_it_holds() {
        let document = Document {
            root: json!({ "/a~1b": { "c": 1 } }),
        };
        let place = below("", "/a~1b");
        assert_eq!(document.at(&below(&place, "c")), Some(&json!(1)));
    }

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
            let mut document = Document { root: written };
            document.unfold("");
            assert_eq!(document.root, unfolded);
        }
    }
}
