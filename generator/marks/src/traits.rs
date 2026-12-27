//! What is done with each trait of a contract.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{Model, text};

/// What is done with a trait.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Handling {
    /// It becomes an extension of `OpenAPI`, a key that begins with `x-`.
    Mark,
    /// `OpenAPI` has a keyword of its own for it, which the plugin does not always write.
    Description,
    /// The same, for the title.
    Title,
    /// The same, for the value that stands in for a missing one.
    Default,
    /// The same, with an extension for what the keyword has no room for.
    Deprecated,
    /// A limit, which the plugin has to have written: it is held against `OpenAPI`.
    Limit,
    /// It says where a part of the contract stands in a call, so it is held against
    /// `OpenAPI` when that part is looked for.
    Form,
    /// It says who may enter, which the document says by `security`: it is held against
    /// that.
    Authentication,
    /// It speaks to the tools of Smithy and says nothing of the server.
    Nothing,
    /// It is not known here, and leaving it out would change what the contract says.
    Unknown,
}

/// The traits of Smithy itself that become extensions.
const MARKS: [&str; 10] = [
    "externalDocumentation",
    "idempotent",
    "internal",
    "readonly",
    "recommended",
    "retryable",
    "sensitive",
    "since",
    "tags",
    "unstable",
];

/// The schemes of authentication of Smithy itself.
pub const AUTHENTICATION: [&str; 4] = [
    "httpApiKeyAuth",
    "httpBasicAuth",
    "httpBearerAuth",
    "httpDigestAuth",
];

/// The extension that holds the message of `@deprecated`.
pub const DEPRECATED: &str = "x-deprecated";
/// The extension of an operation for the input that has no body to stand at.
pub const INPUT: &str = "x-input";
/// The extension of an enum for what is said of its values.
pub const VALUES: &str = "x-enum-values";

/// What is done with the trait of this ID.
pub fn handling(id: &str) -> Handling {
    if id == "aws.protocols#restJson1" {
        return Handling::Form;
    }
    let Some(name) = id.strip_prefix("smithy.api#") else {
        let namespace = id.split('#').next().unwrap_or_default();
        let first = namespace.split('.').next().unwrap_or_default();
        let of_smithy = ["alloy", "aws", "smithy"].contains(&first);
        return if of_smithy {
            Handling::Unknown
        } else {
            Handling::Mark
        };
    };
    match name {
        "documentation" => Handling::Description,
        "title" => Handling::Title,
        "default" => Handling::Default,
        "deprecated" => Handling::Deprecated,
        "length" | "pattern" | "range" | "uniqueItems" => Handling::Limit,
        "enumValue" | "error" | "http" | "httpError" | "httpHeader" | "httpLabel"
        | "httpPayload" | "httpQuery" | "input" | "jsonName" | "output" | "required"
        | "timestampFormat" => Handling::Form,
        "addedDefault" | "clientOptional" | "private" | "suppress" | "synthetic" => {
            Handling::Nothing
        }
        "auth" | "optionalAuth" => Handling::Authentication,
        name if AUTHENTICATION.contains(&name) => Handling::Authentication,
        name if MARKS.contains(&name) => Handling::Mark,
        _ => Handling::Unknown,
    }
}

/// The names of extensions that are taken before the contract is read, each with what
/// it stands for. A mark of the contract with such a name would be read as another.
pub fn taken() -> BTreeMap<String, String> {
    let own = [DEPRECATED, INPUT, VALUES].map(|key| (key.to_owned(), "this program".to_owned()));
    let of_smithy = MARKS.map(|name| (format!("x-{name}"), format!("smithy.api#{name}")));
    own.into_iter()
        .chain(of_smithy)
        .map(|(key, id)| (kebab(&key), id))
        .collect()
}

/// The extension that a mark becomes: its key and its value.
///
/// The plugin writes a trait with `@specificationExtension` by itself, in some places
/// and under its own name, so that name is kept in the others.
pub fn extension(model: &Model, id: &str, value: &Value) -> (String, Value) {
    let definition = model.shape(id);
    let extension = definition
        .and_then(|shape| shape.get("traits"))
        .and_then(|traits| traits.get("smithy.openapi#specificationExtension"));
    if let Some(extension) = extension {
        let key = match text(extension, "as") {
            "" => format!("x-{}", id.replace(['.', '#'], "-")),
            key => key.to_owned(),
        };
        return (key, value.clone());
    }
    let name = id.split_once('#').map_or(id, |(_, name)| name);
    // A trait without members says all by being there.
    let flag = match definition {
        Some(shape) => text(shape, "type") == "structure" && model.members(id).is_empty(),
        None => matches!(
            name,
            "idempotent" | "internal" | "readonly" | "sensitive" | "unstable"
        ),
    };
    let value = if flag {
        Value::Bool(true)
    } else {
        value.clone()
    };
    (format!("x-{}", kebab(name)), value)
}

/// `allowedTo` as `allowed-to`.
fn kebab(name: &str) -> String {
    let letters: Vec<char> = name.chars().collect();
    let mut kebab = String::new();
    for (index, letter) in letters.iter().enumerate() {
        let before = index.checked_sub(1).and_then(|index| letters.get(index));
        let after = letters.get(index + 1);
        let begins_a_word = letter.is_uppercase()
            && before.is_some_and(|before| {
                before.is_lowercase()
                    || before.is_numeric()
                    || before.is_uppercase() && after.is_some_and(|after| after.is_lowercase())
            });
        if begins_a_word {
            kebab.push('-');
        }
        if *letter == '_' {
            kebab.push('-');
        } else {
            kebab.extend(letter.to_lowercase());
        }
    }
    kebab
}

#[cfg(test)]
mod tests {
    use super::{Handling, handling, kebab};

    #[test]
    fn a_name_becomes_words_with_dashes() {
        for (name, words) in [
            ("only", "only"),
            ("allowedTo", "allowed-to"),
            ("HTTPOnly", "http-only"),
            ("level2Reader", "level2-reader"),
            ("snake_case", "snake-case"),
            ("x-enum-values", "x-enum-values"),
        ] {
            assert_eq!(kebab(name), words);
        }
    }

    #[test]
    fn a_namespace_is_of_smithy_by_its_first_word() {
        for (id, expected) in [
            ("alloy#discriminated", Handling::Unknown),
            ("alloy.openapi#openapiExtensions", Handling::Unknown),
            ("aws.api#dataPlane", Handling::Unknown),
            ("smithy.rules#endpointRuleSet", Handling::Unknown),
            ("alloyed.books#mark", Handling::Mark),
            ("example.smithy#mark", Handling::Mark),
        ] {
            assert_eq!(handling(id), expected, "{id}");
        }
    }
}
