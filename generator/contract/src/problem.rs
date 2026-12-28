//! What is told to the user when the program stops.

use std::error::Error;
use std::fmt;

/// One thing that keeps a contract from being used: where it is, what it is and
/// what the user can do about it.
// The order of the fields is the order in which problems are told.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Problem {
    place: String,
    shape: Option<String>,
    what: String,
    remedy: String,
}

impl Problem {
    /// A problem of a whole file, or of a line in it: `place` is its name, with
    /// `:line:column` where they are known.
    #[must_use]
    pub fn new(
        place: impl Into<String>,
        what: impl Into<String>,
        remedy: impl Into<String>,
    ) -> Self {
        Self {
            place: place.into(),
            shape: None,
            what: what.into(),
            remedy: remedy.into(),
        }
    }

    /// The same problem, said of one part of the file, such as a shape.
    #[must_use]
    pub fn of(self, shape: impl Into<String>) -> Self {
        Self {
            shape: Some(shape.into()),
            ..self
        }
    }

    /// The part of the file that it is said of, when it is one.
    #[must_use]
    pub fn part(&self) -> Option<&str> {
        self.shape.as_deref()
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.place)?;
        if let Some(shape) = &self.shape {
            write!(f, ": {shape}")?;
        }
        write!(f, "\n  {}\n  What to do: {}", self.what, self.remedy)
    }
}

/// Every problem that was found, in an order that depends on nothing but them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    problems: Vec<Problem>,
}

impl Refusal {
    /// The problems, sorted by file, then by shape.
    #[must_use]
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
}

impl From<Vec<Problem>> for Refusal {
    fn from(mut problems: Vec<Problem>) -> Self {
        problems.sort();
        Self { problems }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for problem in &self.problems {
            write!(f, "{problem}\n\n")?;
        }
        let count = self.problems.len();
        let noun = if count == 1 { "problem" } else { "problems" };
        write!(f, "refused: {count} {noun}")
    }
}

impl Error for Refusal {}
