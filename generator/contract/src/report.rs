//! Gathers what is wrong with one file.

use crate::Problem;

/// The problems of one file.
#[derive(Clone, Debug)]
pub struct Report {
    name: String,
    /// What was found so far.
    pub problems: Vec<Problem>,
}

impl Report {
    /// Nothing is wrong yet with the file of this name.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            problems: Vec::new(),
        }
    }

    /// Tells what is wrong at a place, a JSON pointer.
    pub fn add(&mut self, place: &str, what: impl Into<String>, remedy: impl Into<String>) {
        let problem = Problem::new(&self.name, what, remedy);
        self.problems.push(problem.of(format!("#{place}")));
    }
}
