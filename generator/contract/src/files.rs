//! Reads the files that the user names, and tells the user what went wrong.

use std::fmt::Display;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The text of a file in UTF-8.
///
/// # Errors
///
/// Why the file cannot be read, and `remedy`: what the user can do about it.
pub fn read(path: &Path, remedy: &str) -> Result<String, String> {
    let name = path.display();
    let bytes = fs::read(path)
        .map_err(|error| format!("cannot read {name}: {error}\n  What to do: {remedy}"))?;
    String::from_utf8(bytes).map_err(|error| {
        format!(
            "cannot read {name}: {}\n  What to do: write it in UTF-8, not in UTF-16 as `>` does in PowerShell 5.",
            error.utf8_error()
        )
    })
}

/// Writes to the standard error. When it is closed there is nobody left to tell, and
/// the exit status says the rest.
pub fn tell(what: &dyn Display) {
    let _ = writeln!(io::stderr(), "{what}");
}
