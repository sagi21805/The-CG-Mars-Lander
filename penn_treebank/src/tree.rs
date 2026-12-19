//! A constituency tree, which borrows its words from the string it was
//! read from.

use crate::error::{ErrorKind, ParseError};
use crate::syntax::{Parenthesized, ParseStream};
use crate::tag::{PhraseTag, PosTag};

/// A sentence's constituency tree. Every word is a slice of the string
/// it was read from, so the sentence is held once.
#[derive(Debug)]
pub enum Tree<'s> {
    Phrase(Phrase<'s>),
    Word(Word<'s>),
}

/// A phrase and its constituents, of which there is at least one.
///
/// `(NP (DT the) (NN tale))`
#[derive(Debug)]
pub struct Phrase<'s> {
    pub tag: PhraseTag,
    pub children: Vec<Tree<'s>>,
}

/// A word and its part of speech, if the tree gives one.
///
/// `(NN government)` -> `Word { tag: Some(NN), text: "government" }`,
/// and link grammar's `government.n-u` -> `Word { tag: None, .. }`
#[derive(Debug)]
pub struct Word<'s> {
    /// `None` for link grammar's words, which have no part of speech.
    pub tag: Option<PosTag>,
    pub text: &'s str,
}

/// The tree in `source`, which holds one tree and nothing after it.
impl<'s> TryFrom<&'s str> for Tree<'s> {
    type Error = ParseError;

    fn try_from(source: &'s str) -> Result<Self, ParseError> {
        let mut input = ParseStream::new(source);
        let Parenthesized(tree) = input.parse()?;
        if !input.is_empty() {
            return Err(input.error(ErrorKind::Expected("the end")));
        }
        Ok(tree)
    }
}
