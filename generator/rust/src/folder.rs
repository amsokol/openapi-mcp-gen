//! The folder that the code is written into. It belongs to the program: nothing in it
//! may be written by hand, and what is no longer needed goes.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::code::Files;
use crate::write::{NEEDS, OWN, THEIRS, TOOLS, UNMARKED};

/// The folder and the files that are in it now.
#[derive(Clone, Debug)]
pub struct Folder {
    path: PathBuf,
    files: Files,
}

impl Folder {
    /// Reads the folder. One that is not there is empty.
    ///
    /// # Errors
    ///
    /// Why it cannot be read, or which file in it is of somebody else.
    pub fn read(path: PathBuf) -> Result<Self, String> {
        let mut files = Files::new();
        if path.exists() {
            collect(&path, &path, &mut files).map_err(|error| {
                let path = path.display();
                format!("cannot read {path}: {error}\n  What to do: name with `output` a folder that this program can read.")
            })?;
        }
        // Some programs change the ends of lines when they bring a file.
        for text in files.values_mut().filter(|text| text.contains("\r\n")) {
            *text = text.replace("\r\n", "\n");
        }
        let is_ours = files.get(FIRST).is_some_and(|text| text.starts_with(OWN));
        if let Some((name, _)) = files
            .iter()
            .find(|(name, text)| !is_own(name, text, is_ours))
        {
            return Err(format!(
                "{} was not written by this program.\n  What to do: move it, or name with `output` a folder that holds only the written code.",
                path.join(name).display()
            ));
        }
        Ok(Self { path, files })
    }

    /// The paths of the files that differ from these, with what is wrong with each.
    #[must_use]
    pub fn stale(&self, files: &Files) -> Vec<String> {
        let names: BTreeSet<&String> = self.files.keys().chain(files.keys()).collect();
        let stale = names.into_iter().filter_map(|name| {
            let what = match (self.files.get(name), files.get(name)) {
                (Some(old), Some(new)) if old == new => return None,
                (Some(_), Some(_)) => "is not what would be written now",
                (None, _) => "is missing",
                (_, None) => "is no longer needed",
            };
            Some(format!("{} {what}", self.path.join(name).display()))
        });
        stale.collect()
    }

    /// Writes the files that changed and takes away those that are no longer needed.
    ///
    /// # Errors
    ///
    /// Why a file cannot be changed.
    pub fn write(&self, files: &Files) -> Result<(), String> {
        let broken = |path: &Path, error: io::Error| {
            let path = path.display();
            format!(
                "cannot write {path}: {error}\n  What to do: name with `output` a folder that this program can write into."
            )
        };
        let changed = files.iter();
        let changed = changed.filter(|(name, text)| self.files.get(*name) != Some(*text));
        let mut changed: Vec<_> = changed.collect();
        // By it the others are known, should the program be stopped on its way.
        changed.sort_by_key(|(name, _)| *name != FIRST);
        for (name, text) in changed {
            let path = self.path.join(name);
            let folder = path.parent().unwrap_or(&self.path);
            fs::create_dir_all(folder).map_err(|error| broken(folder, error))?;
            fs::write(&path, text).map_err(|error| broken(&path, error))?;
        }
        for name in self.files.keys().filter(|name| !files.contains_key(*name)) {
            let path = self.path.join(name);
            fs::remove_file(&path).map_err(|error| broken(&path, error))?;
        }
        Ok(())
    }
}

/// The file that is written first and says of the whole folder that it is ours.
const FIRST: &str = "mod.rs";

/// Whether the file is one that this program writes. In a folder of ours, those of
/// openapi-to-rust and those without a mark in their text are ours too.
fn is_own(name: &str, text: &str, is_ours: bool) -> bool {
    let is_theirs = || text.lines().take(10).any(|line| line.contains(THEIRS));
    let has_no_mark = [TOOLS, NEEDS, UNMARKED].contains(&name);
    text.starts_with(OWN) || (is_ours && (has_no_mark || is_theirs()))
}

/// Reads all files below a folder. Those that begin with a dot are of the system or of
/// an editor. A link is not followed: it is read as a file with nothing in it.
pub fn collect(root: &Path, folder: &Path, files: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let (path, is_link) = (entry.path(), entry.file_type()?.is_symlink());
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        if path.is_dir() && !is_link {
            collect(root, &path, files)?;
        } else if let Ok(name) = path.strip_prefix(root) {
            let names: Vec<_> = name.iter().map(|name| name.to_string_lossy()).collect();
            let text = if is_link {
                Vec::new()
            } else {
                fs::read(&path)?
            };
            let text = String::from_utf8_lossy(&text).into_owned();
            files.insert(names.join("/"), text);
        }
    }
    Ok(())
}
