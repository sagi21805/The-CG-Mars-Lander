//! How each node of a tree reads itself.

use super::stream::{Parenthesized, Parse, ParseStream};
use super::token::{Label, Text};
use crate::error::{ErrorKind, ParseError};
use crate::tag::PosTag;
use crate::tree::{Phrase, Tree, Word};

/// `phrase | word`. The tag decides, because no tag is in both sets.
impl<'s> Parse<'s> for Tree<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        Ok(match input.parse::<Option<Phrase>>()? {
            Some(phrase) => Self::Phrase(phrase),
            None => Self::Word(input.parse()?),
        })
    }
}

/// `tag ("(" tree ")")+`
impl<'s> Parse<'s> for Phrase<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        let tag = input.parse()?;
        let Parenthesized(first) = input.parse()?;
        let mut children = vec![first];
        while let Some(Parenthesized(child)) = input.parse()? {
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
        Ok(Self { tag, text })
    }
}
