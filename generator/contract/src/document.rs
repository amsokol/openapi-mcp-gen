//! An `OpenAPI` document, and ways to a part of it.

use std::collections::BTreeSet;

use serde::Serialize;
use serde_json::ser::PrettyFormatter;
use serde_json::{Map, Serializer, Value, json};

use crate::{Problem, Source, object};

/// The document. A place in it is a JSON pointer.
#[derive(Clone, Debug)]
pub struct Document {
    root: Value,
}

/// The place of a key below another place.
#[must_use]
pub fn below(place: &str, key: &str) -> String {
    format!("{place}/{}", key.replace('~', "~0").replace('/', "~1"))
}

/// The key of a place, as it stands in the document.
#[must_use]
pub fn key(place: &str) -> String {
    let key = place.rsplit_once('/').map_or(place, |(_, key)| key);
    key.replace("~1", "/").replace("~0", "~")
}

impl Document {
    /// Reads the document. `whole` says how to get a whole one, and `newer` how to get
    /// one in version 3.1.
    ///
    /// # Errors
    ///
    /// The [`Problem`] that it is no whole JSON or not of version 3.1.
    pub fn read(source: Source<'_>, whole: &str, newer: &str) -> Result<Self, Problem> {
        let root = object(source, "OpenAPI document", whole)?;
        let version = root.get("openapi").and_then(Value::as_str);
        // Before 3.1 nothing may stand beside a reference, and marks have to.
        if !version.is_some_and(|version| version.starts_with("3.1.")) {
            let what = "The document is not in version 3.1 of OpenAPI.";
            return Err(Problem::new(source.name, what, newer));
        }
        Ok(Value::Object(root).into())
    }

    /// What stands at the place.
    #[must_use]
    pub fn at(&self, place: &str) -> Option<&Value> {
        self.root.pointer(place)
    }

    /// The place of the key below another, when there is something.
    #[must_use]
    pub fn find(&self, place: &str, key: &str) -> Option<String> {
        let place = below(place, key);
        self.at(&place).is_some().then_some(place)
    }

    /// The keys of the object at the place.
    #[must_use]
    pub fn keys(&self, place: &str) -> Vec<String> {
        let object = self.at(place).and_then(Value::as_object);
        object.into_iter().flat_map(Map::keys).cloned().collect()
    }

    /// The places of the items of the array at the place.
    #[must_use]
    pub fn items(&self, place: &str) -> Vec<String> {
        let count = self.at(place).and_then(Value::as_array).map_or(0, Vec::len);
        (0..count)
            .map(|index| below(place, &index.to_string()))
            .collect()
    }

    /// The text under a key of the object at the place, empty when there is none.
    #[must_use]
    pub fn text(&self, place: &str, key: &str) -> &str {
        let value = self.at(place).and_then(|object| object.get(key));
        value.and_then(Value::as_str).unwrap_or_default()
    }

    /// Whether `true` stands under a key of the object at the place.
    #[must_use]
    pub fn says(&self, place: &str, key: &str) -> bool {
        let value = self.at(place).and_then(|object| object.get(key));
        value == Some(&Value::Bool(true))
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

    /// The object at the place, to be changed.
    pub fn object_mut(&mut self, place: &str) -> Option<&mut Map<String, Value>> {
        self.root.pointer_mut(place).and_then(Value::as_object_mut)
    }

    /// The place that the reference at the place leads to, or the place itself.
    #[must_use]
    pub fn resolve(&self, place: &str) -> String {
        match self.text(place, "$ref").strip_prefix('#') {
            Some(target) => target.to_owned(),
            None => place.to_owned(),
        }
    }

    /// The place, and those that references lead to from it one after another.
    #[must_use]
    pub fn chain(&self, place: &str) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut places = Vec::new();
        let mut next = place.to_owned();
        while seen.insert(next.clone()) {
            places.push(next.clone());
            next = self.resolve(&next);
        }
        places
    }

    /// The place at the end of the references that begin at the place.
    #[must_use]
    pub fn end(&self, place: &str) -> String {
        self.chain(place).pop().unwrap_or_default()
    }

    /// The text of the document, its keys by the alphabet.
    ///
    /// # Errors
    ///
    /// None that is known: every value came from JSON.
    pub fn write(&self) -> serde_json::Result<String> {
        write(&self.root)
    }
}

impl From<Value> for Document {
    fn from(root: Value) -> Self {
        Self { root }
    }
}

/// The text of a JSON file, with four spaces for a step and a line break at the end.
///
/// # Errors
///
/// None that is known: every value came from JSON.
pub fn write(value: &impl Serialize) -> serde_json::Result<String> {
    let mut bytes = Vec::new();
    let formatter = PrettyFormatter::with_indent(b"    ");
    value.serialize(&mut Serializer::with_formatter(&mut bytes, formatter))?;
    bytes.push(b'\n');
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{Document, below, key};

    #[test]
    fn a_key_is_a_part_of_a_pointer_whatever_it_holds() {
        let document = Document::from(json!({ "/a~1b": { "c": 1 } }));
        let place = below("", "/a~1b");
        assert_eq!(document.at(&below(&place, "c")), Some(&json!(1)));
        assert_eq!(key(&place), "/a~1b");
    }

    #[test]
    fn references_are_followed_to_their_end_even_in_a_ring() {
        let document = Document::from(json!({
            "a": { "$ref": "#/b" }, "b": { "$ref": "#/c" }, "c": {},
            "d": { "$ref": "#/e" }, "e": { "$ref": "#/d" },
        }));
        assert_eq!(document.chain("/a"), ["/a", "/b", "/c"]);
        assert_eq!(document.end("/a"), "/c");
        assert_eq!(document.end("/d"), "/e");
    }
}
