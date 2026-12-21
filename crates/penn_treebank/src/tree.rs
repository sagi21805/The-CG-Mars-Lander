//! A constituency tree, which borrows its words from the string it was
//! read from.

use crate::error::ParseError;
use crate::syntax::{Rooted, parse_str};
use crate::tag::{PhraseTag, PosTag};

/// A sentence's constituency tree, whose words are `W`s. Stanza's is read
/// with [`TaggedWord`]s and link grammar's with [`LinkWord`]s, and both
/// become [`SentenceWord`](crate::SentenceWord)s once their places in the
/// sentence are known.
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

/// A word of stanza's trees, with its part of speech.
///
/// `(NN government)` -> `TaggedWord { tag: NN, text: "government" }`
#[derive(Debug)]
pub struct TaggedWord<'s> {
    pub tag: PosTag,
    pub text: &'s str,
}

/// A word of link grammar's trees, as link grammar prints it, such as
/// `government.n-u`.
#[derive(Debug)]
pub struct LinkWord<'s>(pub &'s str);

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

/// Stanza's tree, `(ROOT tree)`, with nothing after it.
impl<'s> TryFrom<&'s str> for Tree<TaggedWord<'s>> {
    type Error = ParseError;

    fn try_from(source: &'s str) -> Result<Self, ParseError> {
        let Rooted(tree) = parse_str(source)?;
        Ok(tree)
    }
}

/// Link grammar's tree, which has no `ROOT`, with nothing after it.
impl<'s> TryFrom<&'s str> for Tree<LinkWord<'s>> {
    type Error = ParseError;

    fn try_from(source: &'s str) -> Result<Self, ParseError> {
        parse_str(source)
    }
}
