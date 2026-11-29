//! The rules that build a conceptual graph from a link grammar linkage.

mod english;
#[expect(dead_code, reason = "the rule compiler arrives in later commits")]
mod error;
#[expect(
    dead_code,
    unused_imports,
    reason = "the rule compiler arrives in later commits"
)]
mod hir;
mod language_rules;
mod link_pattern;
#[expect(dead_code, reason = "the rule compiler arrives in later commits")]
mod syntax;
mod word_walk;

pub use language_rules::{FromLinkage, LanguageRules};
