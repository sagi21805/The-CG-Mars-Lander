//! A rules file as written, and how each of its parts reads itself, in the
//! order of `rules/grammar.ebnf`. Declarations have their own types. A
//! walk is read straight into the HIR's [`Walk`](crate::hir::Walk), with
//! its origins in their final type and names where the saves go.
//!
//! Parsing checks what one node can tell alone. [`lower`](crate::lower)
//! checks the rest.

// First, so every module below can use `Token!`.
#[macro_use]
mod token;

mod item;
mod link;
mod stream;
mod walk;

pub(crate) use item::{
    Argument, Declaration, File, ItemConcept, ItemRule,
};
pub(crate) use stream::ParseStream;
pub(crate) use token::Ident;
