//! What the programs of `openapi-mcp-gen` have in common, so that they read a file and
//! refuse one in the same way.

mod files;
mod json;
mod problem;

pub use files::{read, tell};
pub use json::object;
pub use problem::{Problem, Refusal};

/// The version of this library. A program names it beside its own, since two programs
/// with different ones may read a contract differently.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A text to read, and the name by which messages speak of it.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    /// The path of the file as the user gave it.
    pub name: &'a str,
    /// The whole text.
    pub text: &'a str,
}
