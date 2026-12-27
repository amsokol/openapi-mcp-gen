//! Gives times the types of jiff. openapi-to-rust knows those of chrono, which nobody looks
//! after any more, and those of time, which it writes wrong into the JSON of a map.

use proc_macro2::{TokenStream, TokenTree};

use crate::code::{Files, Unknown};
use crate::write::NEEDS;

/// The types of chrono that it writes, each with the one that takes its place. Both write
/// RFC 3339, and jiff leaves out the zeros at the end of a fraction: `.5Z`, not `.500Z`.
const TYPES: [(&str, &str); 2] = [
    ("chrono::DateTime<chrono::Utc>", "jiff::Timestamp"),
    ("chrono::NaiveDate", "jiff::civil::Date"),
];

/// Changes the types in the files.
///
/// # Errors
///
/// Another use of chrono than is known here.
pub fn times(files: &mut Files) -> Result<(), Unknown> {
    let code = files.iter_mut();
    for (path, text) in code.filter(|(path, _)| *path != NEEDS) {
        let tokens: TokenStream = text
            .parse()
            .map_err(|error| format!("{path} cannot be read: {error}"))?;
        let mut names = Vec::new();
        find(tokens, &mut names);
        let mut changes = Vec::new();
        let mut end = 0;
        for start in names {
            let rest = text.get(start..).unwrap_or_default();
            // It is the name of something else, or stands inside of the type before it.
            if start < end || !rest.starts_with("chrono::") {
                continue;
            }
            let known = TYPES.iter().find(|(known, _)| rest.starts_with(known));
            let Some((known, jiff)) = known else {
                return Err(format!(
                    "{path} has a type of chrono that is not known here"
                ));
            };
            end = start + known.len();
            changes.push((start..end, jiff));
        }
        // From the end, so that the places before stay as they are.
        for (place, jiff) in changes.into_iter().rev() {
            text.replace_range(place, jiff);
        }
    }
    Ok(())
}

/// Finds where the name `chrono` stands in the code, and not in a text or a comment.
fn find(tokens: TokenStream, names: &mut Vec<usize>) {
    for token in tokens {
        match token {
            TokenTree::Group(group) => find(group.stream(), names),
            TokenTree::Ident(name) if name == "chrono" => {
                names.push(name.span().byte_range().start);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::times;
    use crate::code::Files;

    fn changed(code: &str) -> Result<String, String> {
        let mut files = Files::from([("types.rs".to_owned(), code.to_owned())]);
        times(&mut files)?;
        Ok(files.remove("types.rs").unwrap_or_default())
    }

    #[test]
    fn only_the_types_are_changed() {
        let code = r#"
/// Not a `chrono::NaiveDate`.
pub struct Loan {
    #[serde(rename = "chrono::NaiveDate")]
    pub chrono: Option<chrono::NaiveDate>,
    pub due: BTreeMap<String, Vec<chrono::DateTime<chrono::Utc>>>,
}
"#;
        let expected = r#"
/// Not a `chrono::NaiveDate`.
pub struct Loan {
    #[serde(rename = "chrono::NaiveDate")]
    pub chrono: Option<jiff::civil::Date>,
    pub due: BTreeMap<String, Vec<jiff::Timestamp>>,
}
"#;
        assert_eq!(changed(code).as_deref(), Ok(expected));
    }

    #[test]
    fn a_type_that_is_not_known_is_refused() {
        let expected = "types.rs has a type of chrono that is not known here";
        let said = changed("pub type Length = chrono::Duration;");
        assert_eq!(said.unwrap_err(), expected);
    }
}
