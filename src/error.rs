//! Why a sentence has no graph.

use penn_treebank::{AlignError, ParseError};

use crate::stanza::PythonError;

/// Why a sentence has no graph. The other sentences still get theirs.
#[derive(Debug, thiserror::Error)]
pub enum SentenceError {
    /// Stanza failed on the sentence.
    #[error("stanza_server.py raised {0}")]
    Stanza(#[from] PythonError),
    /// Stanza's tree doesn't parse.
    #[error(transparent)]
    Tree(#[from] ParseError),
    /// Stanza's tree has a word that the sentence doesn't.
    #[error(transparent)]
    Align(#[from] AlignError),
    /// Link grammar can't read or parse the sentence.
    #[error(transparent)]
    LinkGrammar(#[from] link_grammar::Error),
    /// Link grammar finds no linkage with a tree to score.
    #[error("no linkage")]
    NoLinkage,
}
