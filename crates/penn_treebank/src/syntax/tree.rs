//! How each node of a tree reads itself. Both parsers' trees have the same
//! phrases, and differ only in how they write a word.

use super::stream::{Parse, ParseStream};
use super::token::{CloseParen, Label, OpenParen, PhraseStart, Text};
use crate::error::{ErrorKind, ParseError};
use crate::tag::PosTag;
use crate::tree::{Phrase, TaggedWord, Tree};

/// `phrase | word`. The tag decides, because no tag is in both sets.
impl<'s, W: Parse<'s>> Parse<'s> for Tree<W> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        Ok(match input.parse()? {
            Some(phrase) => Self::Phrase(phrase),
            None => Self::Word(input.parse()?),
        })
    }
}

/// `"(" tag tree+ ")"`
///
/// At `)` a tree fails before reading a token, so `Option<Tree>` ends the
/// phrase there.
impl<'s, W: Parse<'s>> Parse<'s> for Phrase<W> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        let PhraseStart(tag) = input.parse()?;
        let mut children = vec![input.parse()?];
        while let Some(child) = input.parse()? {
            children.push(child);
        }
        input.parse::<CloseParen>()?;
        Ok(Self { tag, children })
    }
}

/// `"(" tag text ")"`
impl<'s> Parse<'s> for TaggedWord<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        input.parse::<OpenParen>()?;
        let label: Label = input.parse()?;
        let tag = PosTag::try_from(label.text).map_err(|tag| {
            ParseError::new(
                label.at,
                ErrorKind::UnknownTag(tag.to_owned()),
            )
        })?;
        let Text(text) = input.parse()?;
        input.parse::<CloseParen>()?;
        Ok(Self { tag, text })
    }
}
