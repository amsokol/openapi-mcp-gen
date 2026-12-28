//! Finds the schemas that are the same under several names, so that one type is written for
//! all of them. The first keeps its schema, the others lead to it, and openapi-to-rust makes
//! of each of them another name of the type.

use std::collections::{BTreeMap, BTreeSet};

use openapi_mcp_contract::{Document, Kind, Problem, Refusal, below, key, parts};
use serde_json::json;

const SCHEMAS: &str = "/components/schemas";

/// A document in which each schema stands once.
#[derive(Clone, Debug)]
pub struct Joined {
    /// The document with a reference to the first in place of each schema that says the same but
    /// for its descriptions, and with every reference to such a schema led to the first. That is
    /// the one with the shortest name, and of several the first by the alphabet.
    pub document: Document,
    /// The first of each schema that is one no more.
    firsts: BTreeMap<String, String>,
}

impl Joined {
    /// Whether there was nothing to join.
    pub fn is_same(&self) -> bool {
        self.firsts.is_empty()
    }

    /// The place in the first for that of a copy, or for one inside of it.
    pub fn first(&self, place: &str) -> Option<String> {
        let inside = place.strip_prefix(&below(SCHEMAS, ""))?;
        let (copy, rest) = inside.split_at(inside.find('/').unwrap_or(inside.len()));
        let first = self.firsts.get(&key(copy))?;
        Some(format!("{}{rest}", below(SCHEMAS, first)))
    }

    /// The document as it is, with nothing joined.
    pub fn apart(document: &Document) -> Self {
        Self {
            document: document.clone(),
            firsts: BTreeMap::new(),
        }
    }

    /// The problems of the joined document, and with them those that the copies have for the
    /// same reason. `apart` holds all that are found when nothing is joined.
    pub fn all(&self, refusal: &Refusal, apart: &Refusal) -> Refusal {
        let mut problems = refusal.problems().to_vec();
        let places: BTreeSet<_> = problems.iter().filter_map(Problem::part).collect();
        let is_of_a_copy = |problem: &&Problem| {
            let place = problem.part().and_then(|part| part.strip_prefix('#'));
            let first = place.and_then(|place| self.first(place));
            first.is_some_and(|first| places.contains(format!("#{first}").as_str()))
        };
        let copies = apart.problems().iter().filter(is_of_a_copy);
        let copies: Vec<_> = copies.cloned().collect();
        problems.extend(copies);
        problems.into()
    }
}

/// Joins the schemas that are the same.
pub fn joined(document: &Document) -> Joined {
    // What is compared: the marks stand in it too, so a secret is never one with what is none.
    let mut bare = document.clone();
    for (place, _) in schemas(document) {
        bare.remove(&place, "description");
    }
    let mut names = document.keys(SCHEMAS);
    names.retain(|name| has_type(document, &below(SCHEMAS, name)));
    names.sort_by_cached_key(|name| (name.chars().count(), name.clone()));
    let choices = Choices::read(document);

    // From each copy to the first. Two schemas can become the same only when those that they
    // refer to have, so this goes on until nothing new is found.
    let mut firsts: BTreeMap<String, String> = BTreeMap::new();
    loop {
        let led = led(&bare, &firsts);
        let mut seen: BTreeMap<String, Vec<&String>> = BTreeMap::new();
        let mut found = Vec::new();
        for name in names.iter().filter(|name| !firsts.contains_key(*name)) {
            let text = json!(led.at(&below(SCHEMAS, name))).to_string();
            let alike = seen.entry(text).or_default();
            let first = alike
                .iter()
                .find(|first| choices.can_be_one(first, name, &firsts, &found));
            match first {
                Some(first) => found.push((name.clone(), (*first).clone())),
                None => alike.push(name),
            }
        }
        if found.is_empty() {
            break;
        }
        for (copy, first) in found {
            // Those that led to the copy so far lead to its first now.
            for other in firsts.values_mut().filter(|other| **other == copy) {
                other.clone_from(&first);
            }
            firsts.insert(copy, first);
        }
    }

    let mut joined = led(document, &firsts);
    for (copy, first) in &firsts {
        let reference = json!({ "$ref": format!("#{}", below(SCHEMAS, first)) });
        joined.set(SCHEMAS, copy, reference);
    }
    Joined {
        document: joined,
        firsts,
    }
}

/// Every schema of the document, by its place.
fn schemas(document: &Document) -> impl Iterator<Item = (String, Kind)> {
    let parts = parts(document).into_iter();
    parts.filter(|(_, kind)| *kind == Kind::Schema)
}

/// The name of the schema that a reference at the place leads to.
fn target(document: &Document, place: &str) -> Option<String> {
    let target = document.text(place, "$ref").strip_prefix('#')?;
    target.starts_with(&below(SCHEMAS, "")).then(|| key(target))
}

/// The document with the references to a copy led to the first.
fn led(document: &Document, firsts: &BTreeMap<String, String>) -> Document {
    let mut led = document.clone();
    for (place, _) in schemas(document) {
        if let Some(first) = target(document, &place).and_then(|name| firsts.get(&name)) {
            led.set(&place, "$ref", json!(format!("#{}", below(SCHEMAS, first))));
        }
    }
    led
}

/// Whether openapi-to-rust writes a type for the schema or for something in it. A plain text
/// or a list of a named schema is another name of a type of Rust as it is, and there a name
/// such as `Title` must not become `Isbn`.
fn has_type(document: &Document, schema: &str) -> bool {
    const TYPED: [&str; 8] = [
        "additionalProperties",
        "allOf",
        "anyOf",
        "const",
        "enum",
        "oneOf",
        "patternProperties",
        "properties",
    ];
    let has = |key: &str| document.find(schema, key);
    let kind = document.at(&below(schema, "type"));
    TYPED.iter().any(|key| has(key).is_some())
        || kind.is_some_and(|kind| kind.to_string().contains("\"object\""))
        || has("items").is_some_and(|items| has_type(document, &items))
}

/// Adds the names of the schemas that one of a choice is, or that it is made of or holds. The
/// variants, and the words of a `discriminator`, are named after them.
fn held(document: &Document, place: &str, names: &mut BTreeSet<String>) {
    names.extend(target(document, place));
    for key in ["allOf", "anyOf", "oneOf", "prefixItems"] {
        for item in document.items(&below(place, key)) {
            held(document, &item, names);
        }
    }
    for key in ["additionalProperties", "items"] {
        if let Some(item) = document.find(place, key) {
            held(document, &item, names);
        }
    }
}

/// The schemas that stand side by side as a choice.
struct Choices {
    /// Those of each choice.
    sets: Vec<BTreeSet<String>>,
    /// Those of a choice that a word in the value makes. Without a list of the words it is the
    /// name of the schema.
    named: BTreeSet<String>,
}

impl Choices {
    fn read(document: &Document) -> Self {
        let mut choices = Self {
            sets: Vec::new(),
            named: BTreeSet::new(),
        };
        for (place, _) in schemas(document) {
            let word = below(&place, "discriminator");
            for key in ["anyOf", "oneOf"] {
                let mut set = BTreeSet::new();
                for item in document.items(&below(&place, key)) {
                    held(document, &item, &mut set);
                }
                if document.at(&word).is_some() {
                    choices.named.extend(set.iter().cloned());
                }
                choices.sets.push(set);
            }
            // The words can lead to schemas that the choice does not name.
            let words = below(&word, "mapping");
            for key in document.keys(&words) {
                let name = document.text(&words, &key);
                let path = name.strip_prefix('#').filter(|path| path.contains('/'));
                choices
                    .named
                    .insert(path.map_or_else(|| name.to_owned(), self::key));
            }
        }
        choices
    }

    /// Whether the second can become another name of the first. Where the logic chooses
    /// between two, they stay two, or it could no longer say which it means.
    fn can_be_one(
        &self,
        first: &str,
        copy: &str,
        firsts: &BTreeMap<String, String>,
        found: &[(String, String)],
    ) -> bool {
        let all = |name: &str| -> BTreeSet<String> {
            let copies = firsts
                .iter()
                .chain(found.iter().map(|(copy, first)| (copy, first)));
            let copies = copies.filter(|(_, first)| *first == name);
            let mut all: BTreeSet<String> = copies.map(|(copy, _)| copy.clone()).collect();
            all.insert(name.to_owned());
            all
        };
        let (ones, others) = (all(first), all(copy));
        let is_choice =
            |set: &BTreeSet<String>| !set.is_disjoint(&ones) && !set.is_disjoint(&others);
        !self.named.contains(copy) && !self.sets.iter().any(is_choice)
    }
}

#[cfg(test)]
mod tests {
    use openapi_mcp_contract::{Document, Refusal, Report};
    use serde_json::{Value, json};

    use super::joined;

    fn to(name: &str) -> Value {
        json!({ "$ref": format!("#/components/schemas/{name}") })
    }

    /// What becomes of these schemas.
    fn made(schemas: &Value) -> Value {
        let whole = json!({ "openapi": "3.1.0", "components": { "schemas": schemas } });
        let made = joined(&Document::from(whole));
        made.document.at("/components/schemas").cloned().unwrap()
    }

    fn object(member: &Value) -> Value {
        json!({ "type": "object", "properties": { "member": member } })
    }

    #[test]
    fn a_copy_leads_to_the_one_with_the_shortest_name() {
        let mut copy = object(&json!({ "type": "string", "description": "A word." }));
        copy["description"] = json!("Another.");
        let book = object(&json!({ "type": "string" }));
        let made = made(&json!({
            "ABookOfTheLibrary": copy, "Tome": book, "Book": book, "List": object(&to("Tome")),
        }));
        assert_eq!(made["ABookOfTheLibrary"], to("Book"));
        assert_eq!(made["Tome"], to("Book"));
        assert_eq!(made["Book"], book);
        assert_eq!(made["List"], object(&to("Book")));
    }

    #[test]
    fn a_place_in_a_copy_is_one_in_the_first() {
        let one = object(&json!({ "const": "LATE" }));
        let schemas = json!({ "Late": one, "A/Copy": one });
        let made = joined(&Document::from(
            json!({ "components": { "schemas": schemas } }),
        ));
        let first = |place: &str| made.first(&format!("/components/schemas/{place}"));
        let expected = "/components/schemas/Late/properties/member".to_owned();
        assert_eq!(first("A~1Copy/properties/member"), Some(expected));
        assert_eq!(first("Late/properties/member"), None);
        let whole = "/components/schemas/Late".to_owned();
        assert_eq!(first("A~1Copy"), Some(whole));
    }

    #[test]
    fn a_problem_of_the_first_is_one_of_each_copy() {
        let one = object(&json!({ "type": "string", "pattern": "(?=x)y" }));
        let schemas = json!({ "Late": one, "TooLate": one, "Other": { "type": "object" } });
        let made = joined(&Document::from(
            json!({ "components": { "schemas": schemas } }),
        ));
        let refusal = |places: &[&str]| {
            let mut report = Report::new("openapi.json");
            for place in places {
                report.add(
                    &format!("/components/schemas/{place}"),
                    "Wrong.",
                    "mend it.",
                );
            }
            Refusal::from(report.problems)
        };
        let member = "Late/properties/member";
        let copy = "TooLate/properties/member";
        // What is wrong only when nothing is joined is no problem.
        let apart = refusal(&[member, copy, "TooLate", "Other"]);
        assert_eq!(
            made.all(&refusal(&[member]), &apart),
            refusal(&[member, copy])
        );
    }

    #[test]
    fn those_that_hold_copies_become_copies_after_them() {
        let made = made(&json!({
            "Get": { "oneOf": [to("GetLost"), to("GetLate")] },
            "Take": { "oneOf": [to("TakeLost"), to("TakeLate")] },
            "GetLost": object(&json!({ "const": "LOST" })),
            "TakeLost": object(&json!({ "const": "LOST" })),
            "GetLate": object(&json!({ "const": "LATE" })),
            "TakeLate": object(&json!({ "const": "LATE" })),
            "GetAll": object(&to("Get")),
            "TakeAll": object(&to("Take")),
        }));
        assert_eq!(made["Take"], to("Get"));
        assert_eq!(made["TakeAll"], to("GetAll"));
        assert_eq!(
            made["Get"],
            json!({ "oneOf": [to("GetLost"), to("GetLate")] })
        );
    }

    /// `description` can be the name of a member too, and there it says something.
    #[test]
    fn what_differs_in_more_than_words_stays_apart() {
        let text = json!({ "type": "string" });
        let secret = json!({ "type": "string", "x-secret": true });
        let mut marked = object(&text);
        marked["x-owner"] = json!("desk");
        let named = |kind: &str| {
            json!({
                "type": "object", "properties": { "description": { "type": kind } },
            })
        };
        let schemas = json!({
            "Book": object(&text), "Secret": object(&secret), "Marked": marked,
            "Limited": object(&json!({ "type": "string", "maxLength": 5 })),
            "Word": named("string"), "Number": named("integer"),
        });
        assert_eq!(made(&schemas), schemas);
    }

    /// Each is another name of a type of Rust as it is.
    #[test]
    fn a_plain_value_keeps_its_name() {
        let text = json!({ "type": "string", "maxLength": 9 });
        let list = json!({ "type": "array", "items": to("Isbn") });
        let schemas = json!({
            "Isbn": text, "Title": text, "Isbns": list, "Others": list,
            "Book": object(&to("Title")),
        });
        assert_eq!(made(&schemas), schemas);

        let list = json!({ "type": "array", "items": object(&text) });
        let made = made(&json!({ "Books": list, "Others": list }));
        assert_eq!(made["Others"], to("Books"));
    }

    /// Else the logic could no longer say which of the two it means.
    #[test]
    fn a_choice_stays_one() {
        let one = object(&json!({ "type": "string" }));
        let made = made(&json!({
            "Pet": { "anyOf": [to("Cat"), to("Dog")] },
            "Animal": { "anyOf": [to("Kitty"), to("Puppy")] },
            "Cat": one, "Dog": one, "Kitty": one, "Puppy": one,
        }));
        assert_eq!(made["Pet"], json!({ "anyOf": [to("Cat"), to("Dog")] }));
        assert_eq!(made["Kitty"], to("Cat"));
        assert_eq!(made["Puppy"], to("Dog"));
        assert_eq!(made["Animal"], to("Pet"));
    }

    /// The names of the variants come from what they hold, however it is wrapped.
    #[test]
    fn a_choice_stays_one_when_something_stands_around_its_schemas() {
        let one = object(&json!({ "type": "string" }));
        let wraps = [
            |inner: Value| json!({ "allOf": [inner] }),
            |inner: Value| json!({ "anyOf": [inner, { "type": "null" }] }),
            |inner: Value| json!({ "type": "array", "items": inner }),
            |inner: Value| json!({ "type": "array", "prefixItems": [inner] }),
            |inner: Value| json!({ "type": "object", "additionalProperties": inner }),
        ];
        for wrap in wraps {
            for others in [
                [wrap(to("Cat")), wrap(to("Dog"))],
                [wrap(to("Cat")), to("Dog")],
            ] {
                let schemas = json!({ "Pet": { "oneOf": others }, "Cat": one, "Dog": one });
                assert_eq!(made(&schemas), schemas);
            }
        }
    }

    /// The name is the word that stands in the value.
    #[test]
    fn a_schema_whose_name_is_a_word_of_the_value_keeps_it() {
        let one = object(&json!({ "type": "string" }));
        let word = json!({ "propertyName": "member" });
        let schemas = json!({
            "Animal": { "oneOf": [to("Kitten"), to("Text")], "discriminator": word },
            "Cat": one, "Kitten": one, "Text": object(&json!({ "type": "integer" })),
        });
        assert_eq!(made(&schemas), schemas);
    }

    #[test]
    fn a_schema_that_a_word_of_the_value_leads_to_keeps_its_name() {
        let one = object(&json!({ "type": "string" }));
        let other = object(&json!({ "type": "integer" }));
        let word = json!({ "propertyName": "member" });
        let wrapped = json!({ "allOf": [to("Kitten")] });
        let schemas = json!({
            "Animal": { "anyOf": [wrapped, to("Text")], "discriminator": word },
            "Cat": one, "Kitten": one, "Text": other,
        });
        assert_eq!(made(&schemas), schemas);

        // Those that are built on a schema can be named by it alone.
        let mapping = json!({ "k": "#/components/schemas/Kitten", "p": "Puppy" });
        let mut animal = other;
        animal["discriminator"] = json!({ "propertyName": "member", "mapping": mapping });
        let schemas = json!({ "Animal": animal, "Cat": one, "Kitten": one, "Puppy": one });
        assert_eq!(made(&schemas), schemas);
    }

    #[test]
    fn a_schema_that_holds_itself_is_no_reason_to_go_on_for_ever() {
        let schemas = json!({ "Tree": object(&to("Tree")), "Bush": object(&to("Bush")) });
        assert_eq!(made(&schemas), schemas);
    }
}
