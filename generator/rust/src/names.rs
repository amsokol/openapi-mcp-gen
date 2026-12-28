//! Finds the names that the types inside of a schema would have if it were not the same as
//! another, such as `BookLostCode` for a member `code` of `BookLost`. For the schemas
//! themselves openapi-to-rust writes them.

use std::collections::{BTreeMap, BTreeSet};

use syn::{GenericArgument, PathArguments, Type};

use crate::code::{Code, Field, Form, TYPES, name};
use crate::same::Joined;

/// The names that are lost, each with the type of the service that it is another name of.
/// `apart` is the code of the document as it is, `code` that of the joined one.
pub fn names(joined: &Joined, apart: &Code, code: &Code) -> BTreeMap<String, String> {
    let places = code.types.iter();
    let places = places.filter_map(|(name, shape)| Some((shape.place.as_deref()?, name)));
    let places: BTreeMap<&str, &String> = places.collect();

    // The comments tell which two types are of one schema. Not every type has one, so the
    // others are found by what holds them.
    let mut pairs = Pairs {
        apart,
        code,
        left: Vec::new(),
    };
    for (name, shape) in &apart.types {
        let place = shape.place.as_deref();
        let place = place.map(|place| joined.first(place).unwrap_or_else(|| place.to_owned()));
        if let Some(own) = place.and_then(|place| places.get(place.as_str())) {
            pairs.left.push((name.clone(), (*own).clone()));
        }
    }
    let mut names = BTreeMap::new();
    let mut seen = BTreeSet::new();
    while let Some(pair) = pairs.left.pop() {
        if !seen.insert(pair.clone()) {
            continue;
        }
        let (name, own) = pair;
        pairs.within(&name, &own);
        let builder = |name: &str| format!("{name}Builder");
        pairs.add(builder(&name), builder(&own));
        let is_free = !code.types.contains_key(&name) && !code.others.contains(&name);
        if is_free && code.types.get(&own).is_some_and(|own| own.file == TYPES) {
            names.insert(name, own);
        }
    }
    names
}

/// Types of both codes that are of the same schema.
struct Pairs<'a> {
    apart: &'a Code,
    code: &'a Code,
    /// Those that were not looked into yet.
    left: Vec<(String, String)>,
}

impl Pairs<'_> {
    fn add(&mut self, name: String, own: String) {
        if self.apart.types.contains_key(&name) && self.code.types.contains_key(&own) {
            self.left.push((name, own));
        }
    }

    /// Adds the types that two hold in the same place.
    fn within(&mut self, name: &str, own: &str) {
        let (apart, code) = (self.apart, self.code);
        let (Some(name), Some(own)) = (apart.types.get(name), code.types.get(own)) else {
            return;
        };
        match (&name.form, &own.form) {
            (Form::Struct(fields), Form::Struct(others)) => {
                for field in fields {
                    let is_same = |other: &&Field| {
                        (&other.wire, &other.name, other.rest)
                            == (&field.wire, &field.name, field.rest)
                    };
                    if let Some(other) = others.iter().find(is_same) {
                        self.between(&field.kind, &other.kind);
                    }
                }
            }
            (Form::Union(variants), Form::Union(others)) if variants.len() == others.len() => {
                for ((_, kinds), (_, others)) in variants.iter().zip(others) {
                    for (kind, other) in kinds.iter().zip(others) {
                        self.between(kind, other);
                    }
                }
            }
            // One that names another schema is found by that one.
            (Form::Alias(kind), Form::Alias(other)) if apart.own(kind).is_none() => {
                self.between(kind, other);
            }
            _ => {}
        }
    }

    /// Adds the types that stand in the same place of two others.
    fn between(&mut self, kind: &Type, other: &Type) {
        let (apart, code) = (self.apart, self.code);
        match (apart.own(kind), code.own(other)) {
            (Some(name), Some(own)) => self.add(name, own),
            // A list that is a type of its own only there.
            (None, Some(mut own)) => {
                let mut seen = BTreeSet::new();
                while let Some(Form::Alias(other)) = code.types.get(&own).map(|own| &own.form) {
                    let Some(next) = code.own(other) else {
                        return self.between(kind, other);
                    };
                    if !seen.insert(own) {
                        return;
                    }
                    own = next;
                }
            }
            (None, None) if name(kind) == name(other) => {
                for (kind, other) in inside(kind).into_iter().zip(inside(other)) {
                    self.between(kind, other);
                }
            }
            _ => {}
        }
    }
}

/// The types between the angle brackets.
fn inside(kind: &Type) -> Vec<&Type> {
    let Type::Path(path) = kind else {
        return Vec::new();
    };
    let last = path.path.segments.last().map(|last| &last.arguments);
    let Some(PathArguments::AngleBracketed(arguments)) = last else {
        return Vec::new();
    };
    let kinds = arguments.args.iter().filter_map(|argument| match argument {
        GenericArgument::Type(kind) => Some(kind),
        _ => None,
    });
    kinds.collect()
}

#[cfg(test)]
mod tests {
    use openapi_mcp_contract::Document;
    use serde_json::{Value, json};

    use super::names;
    use crate::code::{ANSWERS, Code, Files, INTERFACES, Numbered, ROUTER, TYPES, VALIDATION};
    use crate::same::joined;

    /// The code with these types. A line `/// at` names the place of a schema.
    fn code(document: &Document, types: &str, router: &str) -> Code {
        let numbered = Numbered::new(document);
        let lines = types.lines().map(|line| {
            let place = line.trim().strip_prefix("/// at ");
            place.map_or_else(
                || line.to_owned(),
                |place| {
                    let place = format!("/components/schemas/{place}/description");
                    let number = numbered.document.at(&place).and_then(Value::as_str);
                    format!("///{}", number.unwrap())
                },
            )
        });
        let files = [
            (TYPES, lines.collect::<Vec<_>>().join("\n")),
            (INTERFACES, String::new()),
            (ANSWERS, String::new()),
            (ROUTER, router.to_owned()),
            (
                VALIDATION,
                "const VALIDATION_SCHEMA: &str = \"{}\";".to_owned(),
            ),
        ];
        let files = files.map(|(path, text)| (path.to_owned(), text));
        Code::read(&Files::from(files), &numbered).unwrap()
    }

    /// The code of openapi-to-rust for the member `sort` of a schema, a structure in a list,
    /// and for the member `mix`, which is put together and gets no comment.
    fn types(name: &str) -> String {
        format!(
            "/// at {name}
             pub struct {name} {{ pub sort: Vec<{name}SortItem>, pub mix: Option<Box<{name}Mix>> }}
             pub struct {name}Builder {{ value: {name} }}
             /// at {name}/properties/sort/items
             pub struct {name}SortItem {{ pub code: {name}SortItemCode }}
             /// at {name}/properties/sort/items/properties/code
             pub enum {name}SortItemCode {{ A, B }}
             pub struct {name}Mix {{ pub word: {name}MixWord }}
             pub enum {name}MixWord {{ Text(String), Number(i32) }}
             "
        )
    }

    #[test]
    fn each_type_inside_of_a_copy_keeps_its_name() {
        let code_of = json!({ "enum": ["A", "B"] });
        let item = json!({ "type": "object", "properties": { "code": code_of } });
        let word = json!({ "anyOf": [{ "type": "string" }, { "type": "integer" }] });
        let mix = json!({ "allOf": [{ "type": "object", "properties": { "word": word } }] });
        let members = json!({ "sort": { "type": "array", "items": item }, "mix": mix });
        let book = json!({ "type": "object", "properties": members });
        let list = json!({ "type": "array", "items": item });
        let schemas = json!({ "Book": book, "Volume": book, "Page": list, "Sheets": list });
        let whole = json!({ "components": { "schemas": schemas } });
        let document = Document::from(whole);
        let joined = joined(&document);

        let lists = "/// at Page
             pub type Page = Vec<PageItem>;
             /// at Page/items
             pub struct PageItem { pub code: String }
             ";
        let sheets = lists.replace("Page", "Sheets");
        let apart = types("Book") + &types("Volume") + lists + &sheets;
        let apart = code(&document, &apart, "");
        let others = "/// at Volume
             pub type Volume = Book;
             /// at Sheets
             pub type Sheets = Page;";
        let own = types("Book") + lists + others;
        let found = |router: &str| {
            let own = code(&joined.document, &own, router);
            let names = names(&joined, &apart, &own);
            let names = names
                .iter()
                .map(|(name, first)| format!("{name} = {first}"));
            names.collect::<Vec<_>>()
        };
        let expected = [
            "SheetsItem = PageItem",
            "VolumeBuilder = BookBuilder",
            "VolumeMix = BookMix",
            "VolumeMixWord = BookMixWord",
            "VolumeSortItem = BookSortItem",
            "VolumeSortItemCode = BookSortItemCode",
        ];
        assert_eq!(found(""), expected);

        // A name that something else has is none of these.
        let found = found("struct VolumeMix { page: i32 }");
        assert_eq!(found, [&expected[..2], &expected[3..]].concat());
    }
}
