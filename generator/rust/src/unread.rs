//! Takes the long readers out of the code that nobody calls. openapi-to-rust writes some 200
//! lines for each type that is one of several, and a type that is only in answers is never
//! read from JSON.

use std::collections::BTreeSet;
use std::ops::Range;

use syn::spanned::Spanned as _;
use syn::{GenericArgument, Item, PathArguments, Type};

use crate::calls::Call;
use crate::code::{Code, Files, Form, TYPES, Unknown, name, parsed, underive};

/// The trait that reads.
const READS: &str = "Deserialize";

/// Takes out the readers that stand in the code themselves for types that no request holds, and the derived ones of the types that hold such a type. All other types can still
/// be read: that costs nothing, and a program may want it.
///
/// # Errors
///
/// A type that is not written as this program knows it.
pub fn unread(files: &mut Files, code: &Code, calls: &[Call<'_>]) -> Result<(), Unknown> {
    let arguments = calls.iter().flat_map(|call| &call.arguments);
    let mut read = BTreeSet::new();
    let mut left: Vec<String> = arguments
        .flat_map(|argument| named(code, argument.kind))
        .collect();
    while let Some(name) = left.pop() {
        if read.insert(name.clone()) {
            left.extend(held(code, &name));
        }
    }

    let mut out = BTreeSet::new();
    let mut places = readers(files)?;
    places.retain(|(name, _)| !read.contains(name));
    if let Some(text) = files.get_mut(TYPES) {
        // From the end, so that the places before stay as they are.
        for (name, place) in places.into_iter().rev() {
            text.replace_range(place, "");
            out.insert(name);
        }
    }
    // Whoever holds one of them cannot be read either.
    loop {
        let mut holders = code.types.keys().filter(|name| {
            !out.contains(*name) && held(code, name).iter().any(|held| out.contains(held))
        });
        let Some(name) = holders.next().cloned() else {
            return Ok(());
        };
        let shape = code.types.get(&name);
        if let Some(shape) = shape.filter(|shape| !matches!(shape.form, Form::Alias(_))) {
            let name = quote::format_ident!("{name}");
            underive(files, shape.file, &name, READS)?;
        }
        out.insert(name);
    }
}

/// The readers that stand in the code themselves: of which type, and where.
fn readers(files: &Files) -> Result<Vec<(String, Range<usize>)>, Unknown> {
    let text = files.get(TYPES).map_or("", String::as_str);
    let items = parsed(files, TYPES)?.items.into_iter();
    let readers = items.filter_map(|item| {
        let Item::Impl(item) = &item else { return None };
        let (what, _) = item.trait_.as_ref()?;
        if what.segments.last()?.ident != READS {
            return None;
        }
        let place = item.span().byte_range();
        // With the space before it, so that no empty line is left.
        let start = text.get(..place.start)?.trim_end().len();
        Some((name(&item.self_ty)?, start..place.end))
    });
    Ok(readers.collect())
}

/// The types of the service that a type holds right away.
fn held(code: &Code, name: &str) -> Vec<String> {
    let kinds: Vec<&Type> = match code.types.get(name).map(|shape| &shape.form) {
        Some(Form::Alias(kind)) => vec![&**kind],
        Some(Form::Struct(fields)) => fields.iter().map(|field| &field.kind).collect(),
        Some(Form::Union(variants)) => variants.iter().flat_map(|(_, kinds)| kinds).collect(),
        Some(Form::Texts(_)) | None => Vec::new(),
    };
    kinds
        .into_iter()
        .flat_map(|kind| named(code, kind))
        .collect()
}

/// The types of the service that stand in a type, such as `Book` in `Option<Vec<Book>>`.
fn named(code: &Code, kind: &Type) -> Vec<String> {
    let mut names = Vec::new();
    let mut left = vec![kind];
    while let Some(kind) = left.pop() {
        if let Some(own) = code.own(kind) {
            names.push(own);
            continue;
        }
        let Type::Path(path) = kind else { continue };
        for part in &path.path.segments {
            if let PathArguments::AngleBracketed(arguments) = &part.arguments {
                left.extend(arguments.args.iter().filter_map(|argument| match argument {
                    GenericArgument::Type(kind) => Some(kind),
                    _ => None,
                }));
            }
        }
    }
    names
}
