//! The rules that build a conceptual graph from a link grammar linkage.

mod english;
mod error;
#[expect(dead_code, reason = "the matcher arrives in the next commit")]
mod hir;
mod language_rules;
mod link_pattern;
#[expect(dead_code, reason = "the matcher arrives in the next commit")]
mod nfa;
mod syntax;
mod word_walk;

pub use error::CompileError;
pub use language_rules::{FromLinkage, LanguageRules};
pub use nfa::Program;
