//! How each part of a rules file reads itself, in the order of
//! `rules/grammar.ebnf`, straight into the checked
//! [`CheckedFile`](crate::hir::CheckedFile). A walk's saves are resolved
//! as they are read, by the scope of the rule or concept that holds
//! them.

// First, so every module below can use `Token!`.
#[macro_use]
mod token;

mod item;
mod scope;
mod stream;
mod walk;

pub(crate) use stream::ParseStream;
