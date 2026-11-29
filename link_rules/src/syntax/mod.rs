//! The syntax of the rule language, which `rules/grammar.pest` specifies.
//! No `pest` type leaves this module.

pub(crate) mod ast;
mod convert;
mod error;
mod grammar;

use pest::Parser;

use self::convert::GrammarPairs;
use self::error::SyntaxError;
use self::grammar::{Grammar, Rule};

/// The syntax tree of the rules in `source`. It checks their shape only,
/// so a link or a relation that doesn't exist still parses.
pub(crate) fn parse(source: &str) -> Result<ast::File<'_>, SyntaxError> {
    let mut pairs = Grammar::parse(Rule::file, source)?;
    ast::File::try_from(pairs.child())
}
