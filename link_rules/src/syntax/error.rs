//! Why a rules file doesn't parse, and where.

use std::fmt;

/// A place in the source as a person counts it, for error messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// The line, from 1.
    pub line: usize,
    /// The character in the line, from 1.
    pub column: usize,
}

impl Position {
    /// The line and column of the byte `offset`, which is on a character
    /// boundary of `source`.
    pub(crate) fn at(source: &str, offset: usize) -> Self {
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

/// Why a file doesn't follow the grammar. Prints as
/// ``3:14: expected `;` ``.
#[derive(Debug, thiserror::Error)]
#[error("{position}: {kind}")]
pub struct SyntaxError {
    /// Where the parser stopped.
    position: Position,
    /// What was wrong there.
    kind: SyntaxErrorKind,
}

impl SyntaxError {
    /// The error `kind` at `position`.
    pub(super) fn new(position: Position, kind: SyntaxErrorKind) -> Self {
        Self { position, kind }
    }
}

/// What the parser found wrong.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SyntaxErrorKind {
    /// The text doesn't match the grammar.
    #[error("expected {0}")]
    Expected(
        /// What may come next, such as "a link".
        &'static str,
    ),
    /// A punctuation mark is missing.
    #[error("expected `{0}`")]
    ExpectedMark(
        /// The mark, such as `;`.
        &'static str,
    ),
    /// A character that starts no token, such as `%` or a lone `-`.
    #[error("unexpected `{0}`")]
    UnknownCharacter(char),
    /// A longer subscript would panic in `Subscript::new`.
    #[error("a link subscript has at most 9 positions")]
    SubscriptTooLong,
    /// A repetition count overflows.
    #[error("the number doesn't fit in 32 bits")]
    NumberTooLarge,
    /// A range such as `{3,1}`.
    #[error("a repetition's maximum is below its minimum")]
    EmptyRepetition,
}
