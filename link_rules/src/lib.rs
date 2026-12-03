//! The rules that build a conceptual graph from a link grammar linkage.

// First, so every module below can use `Token!`.
#[macro_use]
mod token;

mod english;
mod error;
mod hir;
mod language_rules;
mod link_pattern;
mod lower;
mod nfa;
mod parse;
mod parser;
mod scope;
mod vm;

pub use error::CompileError;
pub use language_rules::{FromLinkage, LanguageRules};
pub use nfa::Program;
