//! What reading a stored document reports: the reading policy, the problems a lenient read
//! lists and the error a strict read throws (DRE-FORMAT-1.4, 1.5).

use std::fmt;

/// What reading does with what it cannot read (DOCE-FORMAT-1.4, 1.5).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unknown {
    /// Refuse the document at the first problem (the default).
    #[default]
    Throw,
    /// Leave out what cannot be read and list it.
    Drop,
    /// Like [`Unknown::Drop`], but keep a node the schema does not know, or whose content it
    /// does not allow, whole as a placeholder written back exactly as it was stored.
    Keep,
}

/// One thing a lenient read left out or kept whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Where it is, such as `sections[0].content[2]`.
    pub path: String,
    /// What is wrong with it.
    pub message: String,
    /// Whether it was kept whole as a placeholder rather than left out.
    pub kept: bool,
}

/// Why a stored document was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatError {
    /// Where the first problem is, such as `sections[0].content[2]`.
    pub path: String,
    /// What is wrong with it.
    pub message: String,
}

impl fmt::Display for FormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for FormatError {}

/// The path of a part of a stored file, built up while reading it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Path(String);

impl Path {
    /// A key of the document's top level, named by itself (`sections`, `template`).
    pub(crate) fn top(key: &str) -> Self {
        Self(key.to_owned())
    }

    /// A key of this part (`.content`, `.attrs.level`).
    pub(crate) fn key(&self, key: &str) -> Self {
        Self(format!("{}.{key}", self.0))
    }

    /// An item of this list (`[2]`).
    pub(crate) fn index(&self, index: usize) -> Self {
        Self(format!("{}[{index}]", self.0))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The problems of one read under one policy.
#[derive(Debug)]
pub(crate) struct Report {
    pub(crate) policy: Unknown,
    pub(crate) problems: Vec<Problem>,
}

impl Report {
    pub(crate) fn new(policy: Unknown) -> Self {
        Self {
            policy,
            problems: Vec::new(),
        }
    }

    /// Reports a problem with a part that is left out: an error under [`Unknown::Throw`], a
    /// listed problem otherwise.
    pub(crate) fn drop(
        &mut self,
        path: &Path,
        message: impl Into<String>,
    ) -> Result<(), FormatError> {
        self.report(path, message.into(), false)
    }

    /// Reports a node kept whole as a placeholder (under [`Unknown::Keep`] only).
    pub(crate) fn keep(&mut self, path: &Path, message: impl Into<String>) {
        self.problems.push(Problem {
            path: path.as_str().to_owned(),
            message: message.into(),
            kept: true,
        });
    }

    fn report(&mut self, path: &Path, message: String, kept: bool) -> Result<(), FormatError> {
        if self.policy == Unknown::Throw {
            return Err(FormatError {
                path: path.as_str().to_owned(),
                message,
            });
        }
        self.problems.push(Problem {
            path: path.as_str().to_owned(),
            message,
            kept,
        });
        Ok(())
    }
}

/// An error that no policy reads past: the value is no stored document at all.
pub(crate) fn fatal(path: &str, message: impl Into<String>) -> FormatError {
    FormatError {
        path: path.to_owned(),
        message: message.into(),
    }
}
