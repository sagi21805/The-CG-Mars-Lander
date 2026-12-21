//! Why a tree doesn't parse, and where.

/// Why a tree doesn't parse, and the byte where. Prints as
/// ``byte 14: unknown tag `FOO` ``.
#[derive(Debug, thiserror::Error)]
#[error("byte {at}: {kind}")]
pub struct ParseError {
    /// The byte of the string where the fault is.
    pub(crate) at: usize,
    /// What it is.
    kind: ErrorKind,
}

impl ParseError {
    /// The error `kind` at the byte `at`.
    pub(crate) fn new(at: usize, kind: ErrorKind) -> Self {
        Self { at, kind }
    }
}

/// What is wrong, found while reading a tree.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ErrorKind {
    /// The text isn't a tree.
    #[error("expected {0}")]
    Expected(
        /// What may come next, such as "a word".
        &'static str,
    ),
    /// A bracket is missing.
    #[error("expected `{0}`")]
    ExpectedMark(
        /// The bracket, `(`, `)` or `(ROOT`.
        &'static str,
    ),
    /// A word's label is no part-of-speech tag.
    #[error("unknown tag `{0}`")]
    UnknownTag(String),
}

/// A tree's word that isn't next in its sentence. Prints as
/// ``byte 12: `Dollars` is not next in the sentence``.
#[derive(Debug, thiserror::Error)]
#[error("byte {at}: `{word}` is not next in the sentence")]
pub struct AlignError {
    /// The byte of the sentence where the word should start.
    at: usize,
    /// The word, as the sentence would write it.
    word: String,
}

impl AlignError {
    /// The word `word` missing at the byte `at`.
    pub(crate) fn new(at: usize, word: &str) -> Self {
        Self {
            at,
            word: word.to_owned(),
        }
    }
}

/// A tree whose number of words isn't the number given for it.
#[derive(Debug, thiserror::Error)]
#[error("the tree has a different number of words than its sentence")]
pub struct WordCountError;
