//! A constituency tree, which borrows its words from the string it was
//! read from.

use crate::error::{ErrorKind, ParseError};
use crate::syntax::{Parenthesized, ParseStream};
use crate::tag::{PhraseTag, PosTag};

/// A sentence's constituency tree, whose words are `W`s. It is read with
/// [`Word`]s, which become [`SentenceWord`](crate::SentenceWord)s once
/// their places in the sentence are known.
#[derive(Debug)]
pub enum Tree<W> {
    Phrase(Phrase<W>),
    Word(W),
}

/// A phrase and its constituents, of which there is at least one.
///
/// `(NP (DT the) (NN tale))`
#[derive(Debug)]
pub struct Phrase<W> {
    pub tag: PhraseTag,
    pub children: Vec<Tree<W>>,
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

impl<W> Tree<W> {
    /// The same tree with `f` applied to each word, left to right, or the
    /// first error `f` returns.
    pub(crate) fn try_map<V, E>(
        self,
        f: &mut impl FnMut(W) -> Result<V, E>,
    ) -> Result<Tree<V>, E> {
        Ok(match self {
            Self::Phrase(Phrase { tag, children }) => {
                let children = children
                    .into_iter()
                    .map(|child| child.try_map(f))
                    .collect::<Result<_, E>>()?;
                Tree::Phrase(Phrase { tag, children })
            }
            Self::Word(word) => Tree::Word(f(word)?),
        })
    }
}

/// The tree in `source`, which holds one tree and nothing after it.
impl<'s> TryFrom<&'s str> for Tree<Word<'s>> {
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
