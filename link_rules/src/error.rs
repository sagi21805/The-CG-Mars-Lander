//! Why a rules file doesn't compile, and where.

use std::fmt;

use crate::hir::HirErrorKind;
use crate::syntax::SyntaxErrorKind;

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

/// Why a rules file doesn't compile. Prints as ``3:14: expected `;` ``.
#[derive(Debug, thiserror::Error)]
#[error("{position}: {kind}")]
pub struct CompileError {
    /// Where the fault is.
    position: Position,
    /// What it is.
    kind: CompileErrorKind,
}

impl CompileError {
    /// The error `kind` at `position`.
    pub(crate) fn new(
        position: Position,
        kind: impl Into<CompileErrorKind>,
    ) -> Self {
        Self {
            position,
            kind: kind.into(),
        }
    }
}

/// Which stage found the fault.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CompileErrorKind {
    /// The text doesn't follow the grammar.
    #[error(transparent)]
    Syntax(#[from] SyntaxErrorKind),
    /// The text follows the grammar, but its names don't resolve.
    #[error(transparent)]
    Hir(#[from] HirErrorKind),
}
