//! The syntax of the rule language, which `rules/grammar.ebnf` specifies.

pub(crate) mod ast;
mod error;
mod lexer;
mod parse;
mod tokens;

pub(crate) use self::error::SyntaxErrorKind;
use self::tokens::Tokens;
use crate::error::CompileError;

/// The syntax tree of the rules in `source`. It checks their shape only,
/// so a link or a relation that doesn't exist still parses.
pub(crate) fn parse(source: &str) -> Result<ast::File<'_>, CompileError> {
    Tokens::new(source)?.parse()
}
