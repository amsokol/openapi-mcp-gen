//! The code that openapi-to-rust wrote, read so that ours fits it. No name is guessed:
//! the program gives openapi-to-rust the document a second time with a number in place
//! of each description, and the comments of the code say from which schema a type came.

use std::collections::BTreeMap;

use openapi_mcp_contract::{Document, Kind, below, parts};
use proc_macro2::Span;
use serde_json::{Value, json};
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Expr, ExprLit, Fields, FnArg, GenericArgument, Ident, Item, Lit, Meta, Pat,
    PathArguments, Signature, Token, TraitItem, Type, UseTree,
};

use crate::limits::{Lost, lost};
use crate::routes::{Route, routes};
use crate::words::lines;

/// The files of a folder, by their paths in it, with `/` between the names.
pub type Files = BTreeMap<String, String>;

/// The types of the service.
pub const TYPES: &str = "types.rs";
/// The interfaces.
pub const INTERFACES: &str = "server/api.rs";
/// The answers of the service.
pub const ANSWERS: &str = "server/errors.rs";
/// The routes of the service.
pub const ROUTER: &str = "server/router.rs";
/// The check of a request.
pub const VALIDATION: &str = "server/validation.rs";

/// The document with a number as the description of each schema. The code comes from it: from
/// a number the comments lead back to the schemas, and openapi-to-rust, which makes names of
/// types from the first words of a description, finds no words in it.
#[derive(Clone, Debug)]
pub struct Numbered {
    /// The document.
    pub document: Document,
    /// Where each schema stands, and what is said of it there.
    places: Vec<(String, String)>,
}

/// From this length on openapi-to-rust makes no name of a description.
const NO_NAME: usize = 101;

impl Numbered {
    /// Numbers the schemas of a document.
    #[must_use]
    pub fn new(document: &Document) -> Self {
        let mut numbered = document.clone();
        let mut places = Vec::new();
        for (place, kind) in parts(document) {
            if kind == Kind::Schema {
                let number = format!("@{}@", places.len());
                numbered.set(&place, "description", json!(format!("{number:NO_NAME$}")));
                let words = document.at(&below(&place, "description"));
                let words = words.and_then(Value::as_str).unwrap_or_default().to_owned();
                places.push((place, words));
            }
        }
        Self {
            document: numbered,
            places,
        }
    }

    /// The place that a comment speaks of.
    fn place(&self, attributes: &[Attribute]) -> Option<String> {
        self.place_of(&comment(attributes)).map(ToOwned::to_owned)
    }

    /// The place whose number stands in a description.
    pub fn place_of(&self, words: &str) -> Option<&str> {
        let (place, _) = words.lines().find_map(|line| self.numbered(line))?;
        Some(place)
    }

    /// The schema whose number a line is.
    fn numbered(&self, line: &str) -> Option<&(String, String)> {
        let number = line.trim().strip_prefix('@')?.strip_suffix('@')?;
        self.places.get(number.parse::<usize>().ok()?)
    }

    /// Puts the words of the document back into the comments of the code.
    ///
    /// # Errors
    ///
    /// Where a number stands in something else than a comment of its own.
    pub fn told(&self, files: Files) -> Result<Files, String> {
        let told = files.into_iter().map(|(name, code)| {
            let mut told = String::with_capacity(code.len());
            for line in code.lines() {
                let words = line.trim_start().strip_prefix("///");
                if let Some((_, words)) = words.and_then(|line| self.numbered(line)) {
                    let (space, _) = line.split_once("///").unwrap_or_default();
                    for line in lines(words) {
                        told.push_str(format!("{space}/// {line}").trim_end());
                        told.push('\n');
                    }
                } else if line
                    .split('@')
                    .any(|part| self.numbered(&format!("@{part}@")).is_some())
                {
                    return Err(format!(
                        "a description stands where this program does not look for one, in {name}"
                    ));
                } else {
                    told.push_str(line);
                    told.push('\n');
                }
            }
            Ok((name, told))
        });
        told.collect()
    }
}

/// The comment of an item.
fn comment(attributes: &[Attribute]) -> String {
    let lines = attributes.iter().filter_map(|attribute| {
        let Meta::NameValue(pair) = &attribute.meta else {
            return None;
        };
        match &pair.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) if pair.path.is_ident("doc") => Some(text.value()),
            _ => None,
        }
    });
    lines.collect::<Vec<_>>().join("\n")
}

/// The interface that the logic implements, one for each tag.
#[derive(Clone)]
pub struct Interface {
    /// The name of the trait.
    pub name: Ident,
    /// The function that makes the routes.
    pub router: Ident,
    /// Its methods.
    pub methods: Vec<Method>,
}

/// A method of an interface.
#[derive(Clone)]
pub struct Method {
    /// The method of HTTP and the address, such as `GET /books`.
    pub address: String,
    /// The signature.
    pub signature: Signature,
}

impl Method {
    /// The arguments: the name and the type of each.
    pub fn arguments(&self) -> impl Iterator<Item = (&Ident, &Type)> {
        self.signature
            .inputs
            .iter()
            .filter_map(|input| match input {
                FnArg::Typed(typed) => match &*typed.pat {
                    Pat::Ident(name) => Some((&name.ident, &*typed.ty)),
                    _ => None,
                },
                FnArg::Receiver(_) => None,
            })
    }
}

/// A type of the service.
#[derive(Clone)]
pub struct Shape {
    /// The file that it stands in.
    pub file: &'static str,
    /// The place of its schema, when it has one.
    pub place: Option<String>,
    /// What it is.
    pub form: Form,
}

/// What a type is.
#[derive(Clone)]
pub enum Form {
    /// Another name of a type.
    Alias(Box<Type>),
    /// A structure.
    Struct(Vec<Field>),
    /// One of several types.
    Union(Vec<(Ident, Vec<Type>)>),
    /// One of several texts: the name of each in the code and in JSON.
    Texts(Vec<(Ident, String)>),
}

impl Form {
    /// The type that this one is another name of.
    const fn alias(&self) -> Option<&Type> {
        match self {
            Self::Alias(kind) => Some(kind),
            _ => None,
        }
    }
}

/// A field of a structure.
#[derive(Clone)]
pub struct Field {
    /// Its name in the code.
    pub name: Ident,
    /// Its name in JSON.
    pub wire: String,
    /// Its type.
    pub kind: Type,
    /// The place of its schema. That of a field for all other members is the schema of
    /// each of them, when the document has one.
    pub place: Option<String>,
    /// Whether it is the field for all other members.
    pub rest: bool,
}

/// The code of openapi-to-rust, as far as ours speaks of it.
#[derive(Clone)]
pub struct Code {
    /// The interfaces.
    pub interfaces: Vec<Interface>,
    /// The routes.
    pub routes: Vec<Route>,
    /// The types, by name.
    pub types: BTreeMap<String, Shape>,
    /// The names of types that something else has too.
    pub twice: Vec<String>,
    /// The names of all that is no type of the service, but stands beside them.
    pub others: Vec<String>,
    /// The limits of requests that it does not look at.
    pub lost: Vec<Lost>,
}

/// What is wrong when the code is not what this program knows.
pub type Unknown = String;

/// A file of the code, read.
pub fn parsed(files: &Files, path: &str) -> Result<syn::File, Unknown> {
    let text = files
        .get(path)
        .ok_or_else(|| format!("it wrote no {path}"))?;
    syn::parse_file(text).map_err(|error| format!("{path} cannot be read: {error}"))
}

impl Code {
    /// Reads the code that was written for the numbered document.
    ///
    /// # Errors
    ///
    /// What the code lacks.
    pub fn read(files: &Files, numbered: &Numbered) -> Result<Self, Unknown> {
        if !files.contains_key(VALIDATION) {
            return Err(format!("it wrote no {VALIDATION}, so no limit is checked"));
        }
        let routers = routers(&parsed(files, ROUTER)?);
        let mut interfaces = Vec::new();
        for item in parsed(files, INTERFACES)?.items {
            let Item::Trait(item) = item else { continue };
            let name = item.ident;
            let Some(router) = routers.get(&name.to_string()).cloned() else {
                return Err(format!("it wrote no routes for the interface `{name}`"));
            };
            let methods = item.items.into_iter().filter_map(|item| match item {
                TraitItem::Fn(method) => Some(Method {
                    address: address(&method.attrs)?,
                    signature: method.sig,
                }),
                _ => None,
            });
            interfaces.push(Interface {
                name,
                router,
                methods: methods.collect(),
            });
        }
        let mut types: BTreeMap<String, Shape> = BTreeMap::new();
        let mut others = Vec::new();
        for file in [TYPES, INTERFACES, ANSWERS, ROUTER] {
            for item in parsed(files, file)?.items {
                let names = names(&item);
                let is_new = !names.iter().any(|name| types.contains_key(name));
                let shape = [TYPES, INTERFACES]
                    .contains(&file)
                    .then(|| shape(item, file, numbered));
                match (names.as_slice(), shape.flatten()) {
                    ([name], Some(shape)) if is_new => {
                        types.insert(name.clone(), shape);
                    }
                    _ => others.extend(names),
                }
            }
        }
        others.sort();
        others.dedup();
        let mut twice = others.clone();
        twice.retain(|name| types.contains_key(name));
        Ok(Self {
            interfaces,
            routes: routes(files)?,
            types,
            twice,
            others,
            lost: lost(files, numbered)?,
        })
    }

    /// The method for an operation, with the interface that it is of.
    #[must_use]
    pub fn method(&self, address: &str) -> Option<(&Interface, &Method)> {
        self.interfaces.iter().find_map(|interface| {
            let mut methods = interface.methods.iter();
            let method = methods.find(|method| method.address == address)?;
            Some((interface, method))
        })
    }
}

impl Code {
    /// The name of a type of the service, and nothing when it is one of another crate.
    /// openapi-to-rust writes the path when Rust has a type with the same name.
    pub fn own(&self, kind: &Type) -> Option<String> {
        let Type::Path(path) = kind else { return None };
        let path: Vec<_> = path.path.segments.iter().map(|part| &part.ident).collect();
        let (own, before) = path.split_last()?;
        let is_here = before.is_empty() || before.iter().eq(["super", "super", "types"].iter());
        let own = own.to_string();
        (is_here && self.types.contains_key(&own)).then_some(own)
    }

    /// The types that are nothing but another name of themselves, at last.
    pub fn endless(&self) -> impl Iterator<Item = (&String, &Shape)> {
        self.types.iter().filter(|(name, shape)| {
            let mut seen = vec![name.as_str()];
            let mut left = shape.form.alias();
            while let Some(kind) = left {
                let Some(own) = self.own(kind) else {
                    left = within(kind);
                    continue;
                };
                let Some((own, shape)) = self.types.get_key_value(&own) else {
                    return false;
                };
                if own == *name {
                    return true;
                }
                if seen.contains(&own.as_str()) {
                    return false;
                }
                seen.push(own);
                left = shape.form.alias();
            }
            false
        })
    }

    /// The type as it is written outside of the module of the service, there `service`.
    pub fn qualified(&self, kind: &Type) -> Type {
        let mut kind = kind.clone();
        if let Some(own) = self.own(&kind) {
            let own = Ident::new(&own, Span::call_site());
            return syn::parse_quote!(service::#own);
        }
        let is_option = is_option(&kind);
        let Type::Path(path) = &mut kind else {
            return kind;
        };
        for segment in &mut path.path.segments {
            if let PathArguments::AngleBracketed(arguments) = &mut segment.arguments {
                for argument in &mut arguments.args {
                    if let GenericArgument::Type(kind) = argument {
                        *kind = self.qualified(kind);
                    }
                }
            }
        }
        if is_option {
            path.path = syn::Path {
                leading_colon: None,
                segments: path.path.segments.last().cloned().into_iter().collect(),
            };
        }
        kind
    }
}

/// The method of HTTP and the address that a comment names, such as `GET /books`.
pub fn address(attributes: &[Attribute]) -> Option<String> {
    // The words of the document stand before it, and may name another.
    words(attributes).into_iter().rfind(|text| {
        text.split_once(' ').is_some_and(|(method, path)| {
            path.starts_with('/') && method.chars().all(|letter| letter.is_ascii_uppercase())
        })
    })
}

/// What a comment writes between backticks.
pub fn words(attributes: &[Attribute]) -> Vec<String> {
    let comment = comment(attributes);
    let words = comment
        .lines()
        .flat_map(|line| line.split('`').skip(1).step_by(2));
    words.map(ToOwned::to_owned).collect()
}

/// The names that an item takes: its own, those that it brings from elsewhere, and those of
/// the types that a function leaves open.
fn names(item: &Item) -> Vec<String> {
    let own = match item {
        Item::Struct(item) => &item.ident,
        Item::Enum(item) => &item.ident,
        Item::Type(item) => &item.ident,
        Item::Trait(item) => &item.ident,
        Item::Fn(function) => {
            let open = function.sig.generics.type_params();
            return open.map(|open| open.ident.to_string()).collect();
        }
        Item::Use(brought) => {
            let mut names = Vec::new();
            let mut left = vec![&brought.tree];
            while let Some(tree) = left.pop() {
                match tree {
                    UseTree::Path(path) => left.push(&path.tree),
                    UseTree::Name(name) => names.push(name.ident.to_string()),
                    UseTree::Rename(name) => names.push(name.rename.to_string()),
                    UseTree::Group(group) => left.extend(&group.items),
                    UseTree::Glob(_) => {}
                }
            }
            return names;
        }
        _ => return Vec::new(),
    };
    vec![own.to_string()]
}

/// The function that makes the routes of each interface.
fn routers(file: &syn::File) -> BTreeMap<String, Ident> {
    let mut routers = BTreeMap::new();
    for item in &file.items {
        let Item::Fn(function) = item else { continue };
        let bounds: Vec<_> = function
            .sig
            .generics
            .where_clause
            .iter()
            .flat_map(|clause| &clause.predicates)
            .collect();
        // The function for all interfaces together has a bound for each.
        let [syn::WherePredicate::Type(bound)] = bounds.as_slice() else {
            continue;
        };
        let interface = bound.bounds.iter().find_map(|bound| match bound {
            syn::TypeParamBound::Trait(bound) => bound.path.segments.last(),
            _ => None,
        });
        let public = matches!(function.vis, syn::Visibility::Public(_));
        if let Some(interface) = interface.filter(|_| public) {
            routers.insert(interface.ident.to_string(), function.sig.ident.clone());
        }
    }
    routers
}

fn shape(item: Item, file: &'static str, numbered: &Numbered) -> Option<Shape> {
    let (attributes, form) = match item {
        Item::Type(item) => (item.attrs, Form::Alias(item.ty)),
        Item::Struct(item) => {
            let place = numbered.place(&item.attrs);
            let Fields::Named(fields) = item.fields else {
                return None;
            };
            let fields = fields.named.into_iter().filter_map(|field| {
                let name = field.ident?;
                let wire = renamed(&field.attrs).unwrap_or_else(|| bare(&name));
                let document = &numbered.document;
                let rest = is_flat(&field.attrs);
                let own = numbered.place(&field.attrs);
                let place = own.or_else(|| {
                    let place = place.as_deref()?;
                    let key = if rest { None } else { Some(wire.as_str()) };
                    member(document, place, key)
                });
                Some(Field {
                    name,
                    wire,
                    kind: field.ty,
                    place,
                    rest,
                })
            });
            (item.attrs, Form::Struct(fields.collect()))
        }
        Item::Enum(item) => {
            let texts = item
                .variants
                .iter()
                .all(|variant| variant.fields.is_empty());
            let variants = item.variants.into_iter();
            let form = if texts {
                let texts = variants.map(|variant| {
                    let wire = renamed(&variant.attrs);
                    let wire = wire.unwrap_or_else(|| variant.ident.to_string());
                    (variant.ident, wire)
                });
                Form::Texts(texts.collect())
            } else {
                let types = variants.map(|variant| {
                    let types = variant.fields.into_iter().map(|field| field.ty);
                    (variant.ident, types.collect())
                });
                Form::Union(types.collect())
            };
            (item.attrs, form)
        }
        _ => return None,
    };
    let place = numbered.place(&attributes);
    Some(Shape { file, place, form })
}

/// The place of the member of a schema, which may be put together of several, or that of
/// its other members, which have no name.
fn member(document: &Document, schema: &str, name: Option<&str>) -> Option<String> {
    let mut seen = Vec::new();
    let mut left = vec![schema.to_owned()];
    while let Some(place) = left.pop() {
        for place in document.chain(&place) {
            if seen.contains(&place) {
                continue;
            }
            let member = match name {
                Some(name) => document.find(&below(&place, "properties"), name),
                None => document.find(&place, "additionalProperties"),
            };
            if member.is_some() {
                return member;
            }
            for key in ["allOf", "anyOf", "oneOf"] {
                left.extend(document.items(&below(&place, key)));
            }
            seen.push(place);
        }
    }
    None
}

/// The name of a field as it is written, without what lets it be a word of Rust.
pub fn bare(name: &Ident) -> String {
    let name = name.to_string();
    name.strip_prefix("r#").unwrap_or(&name).to_owned()
}

/// What stands in the attributes of serde.
fn serde(attributes: &[Attribute]) -> impl Iterator<Item = Meta> {
    let lists = attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("serde"));
    lists.flat_map(|attribute| {
        let all = attribute.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
        all.into_iter().flatten()
    })
}

/// The name in JSON, when it is another than in the code.
fn renamed(attributes: &[Attribute]) -> Option<String> {
    serde(attributes).find_map(|meta| match meta {
        Meta::NameValue(pair) if pair.path.is_ident("rename") => match pair.value {
            Expr::Lit(ExprLit {
                lit: Lit::Str(text),
                ..
            }) => Some(text.value()),
            _ => None,
        },
        _ => None,
    })
}

fn is_flat(attributes: &[Attribute]) -> bool {
    serde(attributes).any(|meta| meta.path().is_ident("flatten"))
}

/// The name of a type without its path, such as `Option`.
pub fn name(kind: &Type) -> Option<String> {
    let Type::Path(path) = kind else { return None };
    path.path
        .segments
        .last()
        .map(|segment| segment.ident.to_string())
}

/// Whether a value of the type may be left out.
pub fn is_option(kind: &Type) -> bool {
    name(kind).as_deref() == Some("Option")
}

/// The last type between the angle brackets, such as `Book` in `Vec<Book>`.
pub fn within(kind: &Type) -> Option<&Type> {
    let Type::Path(path) = kind else { return None };
    let PathArguments::AngleBracketed(arguments) = &path.path.segments.last()?.arguments else {
        return None;
    };
    arguments
        .args
        .iter()
        .rev()
        .find_map(|argument| match argument {
            GenericArgument::Type(kind) => Some(kind),
            _ => None,
        })
}

/// Takes a trait out of those that are derived for a type.
///
/// # Errors
///
/// When the type is not written as this program knows it.
pub fn underive(files: &mut Files, path: &str, name: &Ident, what: &str) -> Result<(), Unknown> {
    const LIST: &str = "#[derive(";
    let unknown = || format!("`{what}` cannot be taken from `{name}` in {path}");
    let text = files.get_mut(path).ok_or_else(unknown)?;
    let item = ["struct", "enum"].iter().find_map(|kind| {
        let start = format!("\npub {kind} {name} {{");
        text.find(&start)
    });
    let before = item.and_then(|item| text.get(..item)).ok_or_else(unknown)?;
    let start = before.rfind(LIST).ok_or_else(unknown)? + LIST.len();
    let list = before.get(start..).and_then(|list| list.split(')').next());
    let list = list.ok_or_else(unknown)?;
    let end = start + list.len();
    let mut names: Vec<&str> = list.split(',').map(str::trim).collect();
    names.retain(|name| !name.is_empty() && *name != what);
    let names = names.join(", ");
    text.replace_range(start..end, &names);

    let file = syn::parse_file(text).map_err(|_| unknown())?;
    let mut items = file.items.iter().filter_map(|item| match item {
        Item::Struct(item) if item.ident == *name => Some(&item.attrs),
        Item::Enum(item) if item.ident == *name => Some(&item.attrs),
        _ => None,
    });
    let is_out = items
        .next()
        .is_some_and(|attributes| !derives(attributes, what));
    is_out.then_some(()).ok_or_else(unknown)
}

/// Whether the trait is derived.
fn derives(attributes: &[Attribute], what: &str) -> bool {
    let derives = attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("derive"));
    let mut names = derives.flat_map(|attribute| {
        let all = attribute.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated);
        all.into_iter().flatten()
    });
    names.any(|name| {
        let last = name.segments.last();
        last.is_some_and(|name| name.ident == what)
    })
}
