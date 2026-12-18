//! Penn Treebank constituency trees (Marcus et al. 1993), read from the
//! one-line string that stanza prints.

mod error;
mod syntax;
mod tag;
mod tree;

pub use error::ParseError;
pub use tag::{PhraseTag, PosTag};
pub use tree::{Phrase, Tree, Word};
