//! What is to be written: all that the document and the settings say, before the code
//! of the ready generator is known.

use openapi_mcp_contract::{Document, Marks, Operation, Refusal, Report, Source, operations};
use syn::Ident;

use crate::Settings;

const WHOLE: &str = "give a whole document in JSON, YAML is not taken yet.";
const NEWER: &str = "write it in version 3.1, others are not taken yet.";

/// All that is known of the code before it is written.
#[derive(Clone, Debug)]
pub struct Plan {
    /// The name of the document, as messages speak of it.
    pub name: String,
    /// The document.
    pub document: Document,
    /// Its marks.
    pub marks: Marks,
    /// Its operations.
    pub operations: Vec<Operation>,
}

impl Plan {
    /// Reads the settings and the document.
    ///
    /// # Errors
    ///
    /// A [`Refusal`] with everything that was found, not only the first of it.
    pub fn read(settings: Source<'_>, document: Source<'_>) -> Result<Self, Refusal> {
        let read = (
            Settings::read(settings),
            Document::read(document, WHOLE, NEWER),
        );
        let (said, whole) = match read {
            (Ok(said), Ok(whole)) => (said, whole),
            (said, whole) => {
                let problems: Vec<_> = said.err().into_iter().chain(whole.err()).collect();
                return Err(problems.into());
            }
        };
        let marks = Marks::read((document.name, &whole), (settings.name, &said.marks))?;
        let operations = operations((document.name, &whole), &marks)?;
        nameless(document.name, &operations)?;
        Ok(Self {
            name: document.name.to_owned(),
            document: whole,
            marks,
            operations,
        })
    }
}

/// The methods that each value has in the code. A call of an interface could mean them.
const BROUGHT: [&str; 5] = ["clone", "clone_into", "into", "to_owned", "try_into"];

/// Tells of operations whose method would have a name that Rust does not take.
fn nameless(document: &str, operations: &[Operation]) -> Result<(), Refusal> {
    let mut report = Report::new(document);
    for operation in operations {
        let name = &operation.name;
        // Since the edition of 2024 `gen` is a word of Rust too.
        let why = if name == "gen" || syn::parse_str::<Ident>(name).is_err() {
            "which Rust does not take"
        } else if BROUGHT.contains(&name.as_str()) {
            "as one that Rust itself brings"
        } else {
            continue;
        };
        report.add(
            &operation.place,
            format!("The method of the interface would be named `{name}`, {why}."),
            "give the operation another `operationId`.",
        );
    }
    if report.problems.is_empty() {
        Ok(())
    } else {
        Err(report.problems.into())
    }
}
