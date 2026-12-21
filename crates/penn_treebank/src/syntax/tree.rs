//! How each node of a tree reads itself.

use super::stream::{Parenthesized, Parse, ParseStream};
use super::token::{Bare, Label, Text};
use crate::error::{ErrorKind, ParseError};
use crate::tag::PosTag;
use crate::tree::{Phrase, Tree, Word};

/// `phrase | word`. The tag decides, because no tag is in both sets.
impl<'s> Parse<'s> for Tree<Word<'s>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        Ok(match input.parse::<Option<Phrase<_>>>()? {
            Some(phrase) => Self::Phrase(phrase),
            None => Self::Word(input.parse()?),
        })
    }
}

/// `tag child+`
impl<'s> Parse<'s> for Phrase<Word<'s>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        let tag = input.parse()?;
        let Child(first) = input.parse()?;
        let mut children = vec![first];
        while let Some(Child(child)) = input.parse()? {
            children.push(child);
        }
        Ok(Self { tag, children })
    }
}

/// `tag text`
impl<'s> Parse<'s> for Word<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        let label: Label = input.parse()?;
        let tag = PosTag::try_from(label.text).map_err(|tag| {
            ParseError::new(
                label.at,
                ErrorKind::UnknownTag(tag.to_owned()),
            )
        })?;
        let Text(text) = input.parse()?;
        Ok(Self {
            tag: Some(tag),
            text,
        })
    }
}

/// `"(" tree ")" | bare`. One constituent of a phrase. Stanza writes
/// every word in brackets with its tag, and link grammar writes words
/// bare, as in `(NP the US.l government.n-u)`.
struct Child<'s>(Tree<Word<'s>>);

/// At `)` both fail before reading a token, so `Option<Child>` ends the
/// phrase there.
impl<'s> Parse<'s> for Child<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        if let Some(Parenthesized(tree)) = input.parse()? {
            return Ok(Self(tree));
        }
        let Bare(text) = input.parse()?;
        Ok(Self(Tree::Word(Word { tag: None, text })))
    }
}
