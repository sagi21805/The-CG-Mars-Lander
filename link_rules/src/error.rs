//! Why a rules file doesn't compile, and where.

use std::fmt;

/// Why a rules file doesn't compile. Prints as ``3:14: expected `;` ``.
#[derive(Debug, thiserror::Error)]
#[error("{position}: {kind}")]
pub struct CompileError {
    /// Where the fault is.
    position: Position,
    /// What it is.
    kind: ErrorKind,
}

impl CompileError {
    /// `error` with its line and column in `source`.
    pub(crate) fn new(source: &str, error: SpannedError) -> Self {
        Self {
            position: Position::at(source, error.at),
            kind: error.kind,
        }
    }
}

/// What is wrong, and the byte where.
#[derive(Debug)]
pub(crate) struct SpannedError {
    /// The byte of the source where the fault is.
    pub at: usize,
    /// What it is.
    pub kind: ErrorKind,
}

impl SpannedError {
    /// The error `kind` at the byte `at`.
    pub(crate) fn new(at: usize, kind: ErrorKind) -> Self {
        Self { at, kind }
    }
}

/// What is wrong, found while reading a file or lowering it.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ErrorKind {
    /// The text doesn't match the grammar.
    #[error("expected {0}")]
    Expected(
        /// What may come next, such as "a link".
        &'static str,
    ),
    /// A punctuation mark or keyword is missing.
    #[error("expected `{0}`")]
    ExpectedMark(
        /// The mark or keyword, such as `;`.
        &'static str,
    ),
    /// A character that starts no token, such as `%` or a lone `-`.
    #[error("unexpected `{0}`")]
    UnknownCharacter(char),
    /// A longer subscript would panic in `Subscript::new`.
    #[error("a link subscript has at most 9 positions")]
    SubscriptTooLong,
    /// No relation of the language has this link code.
    #[error("no link is named `{0}`")]
    UnknownLink(String),
    /// No concept above has this name.
    #[error("no concept named `{0}` is declared above")]
    UnknownConcept(String),
    /// `ConceptualRelation` has no such variant.
    #[error("no relation is named `{0}`")]
    UnknownRelation(String),
    /// Two rules or concepts share this name.
    #[error("`{0}` is declared twice")]
    DuplicateName(String),
    /// The relation joins a different number of concepts.
    #[error("`{relation}` joins {expected} concepts")]
    ArgumentCount {
        /// The relation as written.
        relation: String,
        /// The number of concepts it joins.
        expected: usize,
    },
    /// The name may be used before any word is saved to it.
    #[error("`{0}` may be used before it is saved")]
    UnsavedName(String),
    /// A save inside a repetition, which the walk may skip.
    #[error(
        "`{0}` is saved inside a repetition, where only a concept's \
         `words` and `quantity` may be saved"
    )]
    NestedSave(String),
    /// A repetition that can pass without a step, so it may never end.
    #[error("a repeated path must take a step every time it runs")]
    RepeatWithoutStep,
    /// A repetition that steps both ways, so it may return to its word.
    #[error(
        "a repeated path steps to one side, but this one steps `.L` and \
         `.R`"
    )]
    RepeatBothSides,
    /// A concept saves to its parameter, which is the caller's word.
    #[error("`{0}` is the caller's word, so the concept can't save to it")]
    ParameterSave(String),
    /// The concept can finish without saving `words`.
    #[error("the concept `{0}` may not save `words`")]
    ConceptWithoutWords(String),
    /// A concept saves to something other than `words` and `quantity`.
    #[error("a concept saves only to `words` and `quantity`, not `{0}`")]
    ConceptOutput(String),
    /// A concept starts a trip from a name other than its parameter.
    #[error(
        "a concept's trips start at its parameter `{parameter}`, not \
         `{name}`"
    )]
    ConceptOrigin {
        /// The name as written.
        name: String,
        /// The concept's parameter.
        parameter: String,
    },
    /// A concept starts a trip from `^`, which only rules have.
    #[error("a concept has no starting link, so it can't use `^`")]
    AnchorInConcept,
}

/// A place in the source as a person counts it, for error messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position {
    /// The line, from 1.
    line: usize,
    /// The character in the line, from 1.
    column: usize,
}

impl Position {
    /// The line and column of the byte `offset`, which is on a character
    /// boundary of `source`.
    fn at(source: &str, offset: usize) -> Self {
        let before = &source[..offset];
        let line_start = before.rfind('\n').map_or(0, |end| end + 1);
        Self {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

/// `3:14`
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}
