//! Keeps secrets out of what is printed: takes the `Debug` that shows all from the types
//! that hold one, and writes one that shows `***` in its place.

use std::collections::{BTreeMap, BTreeSet};

use openapi_mcp_contract::{Document, Kind, Marks, Report, below, parts};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::punctuated::Punctuated;
use syn::{Attribute, Ident, Item, Path, Token};

use crate::calls::{Call, plain};
use crate::code::{ANSWERS, Code, Files, Form, ROUTER, Shape, Unknown, address, bare, words};

/// The secrets of a document, and which of them were found in the code.
struct Secrets<'a> {
    document: &'a Document,
    marks: &'a Marks,
    /// The schemas that a type of its own was written for. It prints itself.
    typed: BTreeSet<&'a str>,
    /// The schemas right inside of another.
    inside: BTreeMap<String, Vec<String>>,
    found: BTreeSet<String>,
}

/// The fields of a type, and whether each is hidden.
type Fields = Vec<(Ident, bool)>;

/// The fields, or nothing when the whole type is a secret.
type Hidden = Option<Fields>;

/// A structure of a file of the service that holds a secret.
type Beside = (&'static str, Ident, Fields);

/// Writes the module `secrets`, and changes the files of the service so that nothing
/// else prints the types in it.
///
/// # Errors
///
/// A type that is not written as this program knows it.
pub fn secrets(
    (document, marks): (&Document, &Marks),
    code: &Code,
    calls: &[Call<'_>],
    files: &mut Files,
    report: &mut Report,
) -> Result<TokenStream, Unknown> {
    let mut secrets = Secrets::new(document, marks, code);
    let mut printed = Vec::new();
    for (name, shape, hidden) in secrets.types(code) {
        let name = format_ident!("{name}");
        silence(files, shape.file, &name)?;
        printed.push(debug(&quote!(service::#name), &name, hidden));
    }
    for (path, name, fields) in secrets.beside(calls, files)? {
        silence(files, path, &name)?;
        printed.push(debug(&quote!(service::#name), &name, Some(fields)));
    }
    for place in secrets.lost() {
        report.add(
            &place,
            "The code would show this secret: openapi-to-rust has no type that this program could change.",
            "take the mark of the secret from here and put it on a member of an object.",
        );
    }
    if printed.is_empty() {
        return Ok(TokenStream::new());
    }
    Ok(quote! {
        use std::fmt;

        use super::service;

        /// Stands for a secret.
        struct Hidden;

        impl fmt::Debug for Hidden {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("***")
            }
        }

        const fn hidden<T>(_: &T) -> Hidden {
            Hidden
        }

        #(#printed)*
    })
}

fn debug(path: &TokenStream, name: &Ident, hidden: Hidden) -> TokenStream {
    let lines = match hidden {
        None => quote!(f.write_str("***")),
        Some(fields) => {
            let title = bare(name);
            let fields = fields.into_iter().map(|(field, is_hidden)| {
                let title = bare(&field);
                if is_hidden {
                    quote!(.field(#title, &hidden(&self.#field)))
                } else {
                    quote!(.field(#title, &self.#field))
                }
            });
            quote!(f.debug_struct(#title) #(#fields)* .finish())
        }
    };
    quote! {
        impl fmt::Debug for #path {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { #lines }
        }
    }
}

impl<'a> Secrets<'a> {
    fn new(document: &'a Document, marks: &'a Marks, code: &'a Code) -> Self {
        let schemas = parts(document).into_iter();
        let schemas = schemas.filter(|(_, kind)| *kind == Kind::Schema);
        let schemas: BTreeSet<String> = schemas.map(|(place, _)| place).collect();
        let mut inside: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for place in &schemas {
            let mut above = place.as_str();
            let holder = loop {
                above = above.rsplit_once('/').map_or("", |(above, _)| above);
                if above.is_empty() || schemas.contains(above) {
                    break above;
                }
            };
            // Those inside of no other stand under the empty place.
            let holder = inside.entry(holder.to_owned()).or_default();
            holder.push(place.clone());
        }
        let shapes = code.types.values();
        let typed = shapes.filter(|shape| !matches!(shape.form, Form::Alias(_)));
        Self {
            document,
            marks,
            typed: typed.filter_map(|shape| shape.place.as_deref()).collect(),
            inside,
            found: BTreeSet::new(),
        }
    }

    fn inside(&self, place: &str) -> Vec<String> {
        self.inside.get(place).cloned().unwrap_or_default()
    }

    /// Whether the place itself is a secret, or what it refers to.
    fn is_secret(&mut self, place: &str) -> bool {
        let mut is_secret = false;
        for place in self.document.chain(place) {
            if self.marks.is_secret(&place) {
                self.found.insert(place);
                is_secret = true;
            }
        }
        is_secret
    }

    /// Whether a value of the schema shows a secret when it is printed. What has a type
    /// of its own prints itself, and is looked at on its own.
    fn shows(&mut self, schema: &str) -> bool {
        let mut shows = false;
        let mut seen = BTreeSet::new();
        let mut left = vec![schema.to_owned()];
        while let Some(place) = left.pop() {
            shows |= self.is_secret(&place);
            let chain = self.document.chain(&place);
            let is_typed = chain
                .iter()
                .any(|place| self.typed.contains(place.as_str()));
            let end = chain.last().cloned().unwrap_or_default();
            if !is_typed && seen.insert(end.clone()) {
                left.extend(self.inside(&end));
            }
        }
        shows
    }

    /// Whether a schema is a secret as a whole, or one that it is put together of.
    fn is_whole(&mut self, schema: &str) -> bool {
        let mut is_whole = false;
        let mut seen = BTreeSet::new();
        let mut left = vec![schema.to_owned()];
        while let Some(place) = left.pop() {
            is_whole |= self.is_secret(&place);
            let end = self.document.end(&place);
            if seen.insert(end.clone()) {
                let all = self.document.items(&below(&end, "allOf"));
                left.extend(all);
            }
        }
        is_whole
    }

    /// The types that hold a secret.
    fn types<'c>(&mut self, code: &'c Code) -> Vec<(&'c String, &'c Shape, Hidden)> {
        let mut types = Vec::new();
        for (name, shape) in &code.types {
            let Some(place) = &shape.place else { continue };
            let is_whole = self.is_whole(place);
            let fields = match &shape.form {
                // It is another name of a type, and whatever has one is looked at.
                Form::Alias(_) => continue,
                Form::Texts(_) => Vec::new(),
                Form::Struct(fields) => {
                    let fields = fields.iter().map(|field| {
                        let shows = field.place.as_ref().is_some_and(|place| self.shows(place));
                        (field.name.clone(), shows)
                    });
                    fields.collect()
                }
                Form::Union(_) => {
                    let mut shows = false;
                    for place in self.inside(place) {
                        shows |= self.shows(&place);
                    }
                    if shows {
                        types.push((name, shape, None));
                        continue;
                    }
                    Vec::new()
                }
            };
            if is_whole {
                types.push((name, shape, None));
            } else if fields.iter().any(|(_, is_hidden)| *is_hidden) {
                types.push((name, shape, Some(fields)));
            }
        }
        types
    }

    /// The structures beside the types, for the parameters of a request and the headers
    /// of an answer, that hold a secret.
    fn beside(&mut self, calls: &[Call<'_>], files: &Files) -> Result<Vec<Beside>, Unknown> {
        let mut secret: BTreeMap<(&str, String, String), bool> = BTreeMap::new();
        for call in calls {
            let operation = call.operation;
            let address = format!("{} {}", operation.method, operation.path);
            for parameter in &operation.parameters {
                let is_secret = self.is_secret(&parameter.place) | self.shows(&parameter.schema);
                let name = (ROUTER, address.clone(), plain(&parameter.name));
                // Two names can be one here, and then neither value is shown.
                *secret.entry(name).or_default() |= is_secret;
            }
            let answers = below(&operation.place, "responses");
            for status in self.document.keys(&answers) {
                let answer = self.document.end(&below(&answers, &status));
                let headers = below(&answer, "headers");
                for header in self.document.keys(&headers) {
                    let place = below(&headers, &header);
                    let schema = below(&self.document.end(&place), "schema");
                    let is_secret = self.is_secret(&place) | self.shows(&schema);
                    let of = format!("{status} {address}");
                    let name = (ANSWERS, of, plain(&header));
                    *secret.entry(name).or_default() |= is_secret;
                }
            }
        }
        let mut found = Vec::new();
        for path in [ROUTER, ANSWERS] {
            for item in crate::code::parsed(files, path)?.items {
                let Item::Struct(item) = item else { continue };
                let Some(mut of) = address(&item.attrs) else {
                    continue;
                };
                if path == ANSWERS {
                    let status = words(&item.attrs).into_iter().next().unwrap_or_default();
                    of = format!("{status} {of}");
                }
                let mut fields = Vec::new();
                for name in item.fields.into_iter().filter_map(|field| field.ident) {
                    // Those of one name are counted: `isbn_2`.
                    let own = plain(&bare(&name));
                    let first = own.trim_end_matches(|letter: char| letter.is_ascii_digit());
                    let named = |own: &str| secret.get(&(path, of.clone(), own.to_owned()));
                    let Some(is_secret) = named(&own).or_else(|| named(first)) else {
                        return Err(format!(
                            "the field `{name}` of `{}` is not known",
                            item.ident
                        ));
                    };
                    fields.push((name, *is_secret));
                }
                if fields.iter().any(|(_, is_secret)| *is_secret) {
                    found.push((path, item.ident, fields));
                }
            }
        }
        Ok(found)
    }

    /// The secrets that no type was found for.
    fn lost(&mut self) -> Vec<String> {
        // What stands in no type is a value by itself, and none of ours prints it.
        for place in self.inside("") {
            self.shows(&place);
        }
        let mut lost: Vec<String> = self.marks.secrets().map(ToOwned::to_owned).collect();
        lost.retain(|place| {
            let is_unused = place.starts_with("/components/")
                && !place.starts_with("/components/schemas/")
                && !self.inside.values().flatten().any(|schema| schema == place);
            !is_unused && !self.found.contains(place)
        });
        lost
    }
}

/// Takes `Debug` out of what is derived for a type.
fn silence(files: &mut Files, path: &str, name: &Ident) -> Result<(), Unknown> {
    let unknown = || format!("`Debug` cannot be taken from `{name}` in {path}");
    let text = files.get_mut(path).ok_or_else(unknown)?;
    let item = ["struct", "enum"].iter().find_map(|kind| {
        let start = format!("\npub {kind} {name} {{");
        text.find(&start)
    });
    let item = item.ok_or_else(unknown)?;
    let before = text.get(..item).unwrap_or_default();
    let derive = before.rfind("#[derive(").ok_or_else(unknown)?;
    let debug = before.get(derive..).and_then(|list| list.find("Debug,"));
    let start = derive + debug.ok_or_else(unknown)?;
    let after = text.get(start + "Debug,".len()..).unwrap_or_default();
    let space = after.len() - after.trim_start().len();
    text.replace_range(start..start + "Debug,".len() + space, "");

    let file = syn::parse_file(text).map_err(|_| unknown())?;
    let mut items = file.items.iter().filter_map(|item| match item {
        Item::Struct(item) if item.ident == *name => Some(&item.attrs),
        Item::Enum(item) if item.ident == *name => Some(&item.attrs),
        _ => None,
    });
    let is_silent = items
        .next()
        .is_some_and(|attributes| !derives_debug(attributes));
    is_silent.then_some(()).ok_or_else(unknown)
}

fn derives_debug(attributes: &[Attribute]) -> bool {
    let derives = attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("derive"));
    let mut names = derives.flat_map(|attribute| {
        let all = attribute.parse_args_with(Punctuated::<Path, Token![,]>::parse_terminated);
        all.into_iter().flatten()
    });
    names.any(|name| name.is_ident("Debug"))
}
