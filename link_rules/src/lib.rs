//! The rules that build a conceptual graph from a link grammar linkage.

// `pattern_type!` was merged into this feature on 2026-11-13.
#![feature(pattern_types)]

mod compiler;
mod error;
mod hir;
mod language_rules;
mod program;
mod syntax;
mod valid_range;
mod vm;

pub use error::CompileError;
pub use language_rules::{FromLinkage, LanguageRules};
pub use program::Program;
