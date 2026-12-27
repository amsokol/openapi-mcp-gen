//! The way through an `OpenAPI` document: which of its parts are what.

use crate::{Document, below};

/// What stands at a place of the document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The document itself.
    Document,
    /// An address with its operations.
    Address,
    /// An operation.
    Operation,
    /// A parameter of an operation.
    Parameter,
    /// The body of a request.
    Body,
    /// An answer of an operation.
    Answer,
    /// A header of an answer.
    Header,
    /// A schema, or a part of one that is a schema itself.
    Schema,
    /// Anything else that may hold marks.
    Other(Other),
}

/// The parts of a document that are only passed through.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Other {
    /// The addresses together.
    Addresses,
    /// The answers of an operation together.
    Answers,
    /// The requests that go back to a caller.
    Callback,
    /// The parts that references lead to.
    Components,
    /// What a body looks like in one media type.
    Media,
    /// What the document says of itself.
    About,
    /// A part of a body that is written in a way of its own.
    Encoding,
    /// The ways to get a token.
    Flows,
    /// What follows after an answer.
    Link,
    /// A way in.
    Scheme,
    /// Where the service is.
    Server,
    /// A part without parts of its own.
    Leaf,
}

/// Where the parts of a part stand.
enum Way {
    /// Under this key.
    One(&'static str),
    /// Under each key of the object under this key.
    Map(&'static str),
    /// In the array under this key.
    List(&'static str),
    /// Under each key that is no mark.
    Each,
}

/// The methods that an address may have, as they are written in the document.
pub const METHODS: [&str; 8] = [
    "delete", "get", "head", "options", "patch", "post", "put", "trace",
];

/// Whether a key is a mark, an extension of `OpenAPI`.
#[must_use]
pub fn is_mark(key: &str) -> bool {
    key.starts_with("x-")
}

fn ways(kind: Kind) -> Vec<(Way, Kind)> {
    use Kind::{Address, Answer, Body, Document, Header, Operation, Parameter, Schema};
    use Other::{
        About, Addresses, Answers, Callback, Components, Encoding, Flows, Leaf, Link, Media,
        Scheme, Server,
    };
    use Way::{Each, List, Map, One};

    let leaf = Kind::Other(Leaf);
    let media = Kind::Other(Media);
    let server = Kind::Other(Server);
    let link = Kind::Other(Link);
    match kind {
        Document => vec![
            (One("components"), Kind::Other(Components)),
            (One("externalDocs"), leaf),
            (One("info"), Kind::Other(About)),
            (One("paths"), Kind::Other(Addresses)),
            (List("servers"), server),
            (List("tags"), leaf),
            (Map("webhooks"), Address),
        ],
        Address => {
            let operations = METHODS.iter().map(|method| (One(method), Operation));
            let rest = [(List("parameters"), Parameter), (List("servers"), server)];
            operations.chain(rest).collect()
        }
        Operation => vec![
            (Map("callbacks"), Kind::Other(Callback)),
            (One("externalDocs"), leaf),
            (List("parameters"), Parameter),
            (One("requestBody"), Body),
            (One("responses"), Kind::Other(Answers)),
            (List("servers"), server),
        ],
        Parameter | Header => vec![
            (Map("content"), media),
            (Map("examples"), leaf),
            (One("schema"), Schema),
        ],
        Body => vec![(Map("content"), media)],
        Answer => vec![
            (Map("content"), media),
            (Map("headers"), Header),
            (Map("links"), link),
        ],
        Schema => {
            let one = [
                "additionalProperties",
                "contains",
                "contentSchema",
                "else",
                "if",
                "items",
                "not",
                "propertyNames",
                "then",
                "unevaluatedItems",
                "unevaluatedProperties",
            ];
            let one = one.map(|key| (One(key), Schema));
            let map = [
                "$defs",
                "dependentSchemas",
                "patternProperties",
                "properties",
            ];
            let map = map.map(|key| (Map(key), Schema));
            let list = ["allOf", "anyOf", "oneOf", "prefixItems"].map(|key| (List(key), Schema));
            let rest = ["discriminator", "externalDocs", "xml"].map(|key| (One(key), leaf));
            one.into_iter().chain(map).chain(list).chain(rest).collect()
        }
        Kind::Other(Addresses | Callback) => vec![(Each, Address)],
        Kind::Other(Answers) => vec![(Each, Answer)],
        Kind::Other(Components) => vec![
            (Map("callbacks"), Kind::Other(Callback)),
            (Map("examples"), leaf),
            (Map("headers"), Header),
            (Map("links"), link),
            (Map("parameters"), Parameter),
            (Map("pathItems"), Address),
            (Map("requestBodies"), Body),
            (Map("responses"), Answer),
            (Map("schemas"), Schema),
            (Map("securitySchemes"), Kind::Other(Scheme)),
        ],
        Kind::Other(Media) => vec![
            (Map("encoding"), Kind::Other(Encoding)),
            (Map("examples"), leaf),
            (One("schema"), Schema),
        ],
        Kind::Other(Encoding) => vec![(Map("headers"), Header)],
        Kind::Other(Scheme) => vec![(One("flows"), Kind::Other(Flows))],
        Kind::Other(Flows) => vec![(Each, leaf)],
        Kind::Other(Link) => vec![(One("server"), server)],
        Kind::Other(Server) => vec![(Map("variables"), leaf)],
        Kind::Other(About) => vec![(One("contact"), leaf), (One("license"), leaf)],
        Kind::Other(Leaf) => vec![],
    }
}

/// Every part of the document that is an object, with what it is. References are not
/// followed: what they lead to stands in the document too.
pub fn parts(document: &Document) -> Vec<(String, Kind)> {
    let mut parts = Vec::new();
    let mut left = vec![(String::new(), Kind::Document)];
    while let Some((place, kind)) = left.pop() {
        if !document
            .at(&place)
            .is_some_and(serde_json::Value::is_object)
        {
            continue;
        }
        let each = |place: &str| -> Vec<String> {
            let keys = document.keys(place);
            keys.iter().map(|key| below(place, key)).collect()
        };
        for (way, kind) in ways(kind) {
            let places = match way {
                Way::One(key) => vec![below(&place, key)],
                Way::Map(key) => each(&below(&place, key)),
                Way::List(key) => document.items(&below(&place, key)),
                Way::Each => {
                    let keys = document.keys(&place);
                    let named = keys.iter().filter(|key| !is_mark(key));
                    named.map(|key| below(&place, key)).collect()
                }
            };
            left.extend(places.into_iter().map(|place| (place, kind)));
        }
        parts.push((place, kind));
    }
    parts.sort_by(|(left, _), (right, _)| left.cmp(right));
    parts
}

/// How the keys of a schema are read when it is copied.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Inside {
    /// The value is a schema.
    Schema,
    /// The value is an object of schemas.
    Schemas,
    /// The value is an array of schemas.
    List,
    /// The value is no schema.
    Nothing,
}

/// What stands under a key of a schema.
pub fn inside(key: &str) -> Inside {
    let ways = ways(Kind::Schema);
    let found = ways.iter().find_map(|(way, kind)| match way {
        _ if *kind != Kind::Schema => None,
        Way::One(name) if *name == key => Some(Inside::Schema),
        Way::Map(name) if *name == key => Some(Inside::Schemas),
        Way::List(name) if *name == key => Some(Inside::List),
        _ => None,
    });
    found.unwrap_or(Inside::Nothing)
}
