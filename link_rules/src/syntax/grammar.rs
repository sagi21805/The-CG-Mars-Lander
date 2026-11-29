//! The generated parser. It has its own module, because the derive creates
//! an enum named `Rule`, which would clash with [`ast::Rule`].
//!
//! [`ast::Rule`]: super::ast::Rule

/// The parser `pest` generates from the grammar.
#[derive(pest_derive::Parser)]
#[grammar = "rules/grammar.pest"]
pub(super) struct Grammar;
