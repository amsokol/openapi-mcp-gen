//! The traits whose value is the only one that a member can have.

use std::str::FromStr;

/// A trait on a structure whose value is the constant value of a member of the structure, such
/// as `@errorCode("BOOK_NOT_FOUND")` for its member `code`. A contract in Smithy has no word
/// for it, so whoever runs the program says it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Constant {
    /// The whole ID of the trait.
    pub(crate) id: String,
    /// The name of the member in the contract.
    pub(crate) member: String,
}

impl FromStr for Constant {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.split_once('=') {
            Some((id, member)) if id.contains('#') && !member.is_empty() => Ok(Self {
                id: id.to_owned(),
                member: member.to_owned(),
            }),
            _ => Err(
                "write the whole ID of a trait, `=` and the name of a member, such as example.library#errorCode=code"
                    .to_owned(),
            ),
        }
    }
}
