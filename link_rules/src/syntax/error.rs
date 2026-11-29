//! Why a rules file doesn't parse, and where.

use std::fmt;

use pest::error::LineColLocation;

use super::grammar::Rule;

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

/// From the `(line, column)` pairs of `pest`.
impl From<(usize, usize)> for Position {
    fn from((line, column): (usize, usize)) -> Self {
        Self { line, column }
    }
}

/// `3:14`
impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// Why a file doesn't follow the grammar. Prints as
/// `3:14: expected save or quantifier`.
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

/// Keeps the position and the message of `pest`, with the grammar's rules
/// named as a person writes them.
impl From<pest::error::Error<Rule>> for SyntaxError {
    fn from(error: pest::error::Error<Rule>) -> Self {
        let error = error.renamed_rules(Rule::written);
        let (LineColLocation::Pos(start)
        | LineColLocation::Span(start, _)) = error.line_col;
        Self::new(
            start.into(),
            SyntaxErrorKind::Grammar(error.variant.message().into_owned()),
        )
    }
}

impl Rule {
    /// How an error message names the rule.
    fn written(&self) -> String {
        match self {
            Self::file => "a declaration".to_owned(),
            Self::EOI => "end of file".to_owned(),
            Self::on_keyword => "`on`".to_owned(),
            Self::concept_keyword => "`concept`".to_owned(),
            Self::save => "`:name`".to_owned(),
            Self::left => "`.L`".to_owned(),
            Self::right => "`.R`".to_owned(),
            Self::code => "a link".to_owned(),
            Self::relation_name => "a relation name".to_owned(),
            other => format!("{other:?}"),
        }
    }
}

/// What the parser found wrong.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SyntaxErrorKind {
    /// The text doesn't match the grammar.
    #[error("{0}")]
    Grammar(
        /// `pest`'s message, which names the grammar rules it expected.
        String,
    ),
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
