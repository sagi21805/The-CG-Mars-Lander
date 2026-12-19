//! Penn Treebank constituency trees (Marcus et al. 1993), read from the
//! one-line strings that stanza and link grammar print.

mod error;
mod phrases;
mod syntax;
mod tag;
mod tree;

pub use error::{AlignError, ParseError};
pub use phrases::{PhraseSpan, Phrases, Score, Span};
pub use tag::{PhraseTag, PosTag};
pub use tree::{Phrase, Tree, Word};
