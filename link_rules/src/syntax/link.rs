//! A step's or an anchor's list of links, and the label each link writes.

use link_grammar::LinkRelation;

use super::stream::{Bracketed, Parse, ParseStream, Punctuated};
use super::token::UpperWord;
use crate::error::{ErrorKind, SpannedError};
use crate::link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS, TypedLinkPattern,
};

/// `"[" link { "|" link } "]"`, in list order.
impl<'s, R: LinkRelation> Parse<'s> for Links<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Bracketed(links): Bracketed<Punctuated<_, Token![|]>> =
            input.parse()?;
        Ok(Self(links.into_iter().collect()))
    }
}

/// Links, if a `[` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Links<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let list: Option<Bracketed<Punctuated<_, Token![|]>>> =
            input.parse()?;
        Ok(
            list.map(|Bracketed(links)| {
                Links(links.into_iter().collect())
            }),
        )
    }
}

impl<'s, R: LinkRelation> Parse<'s> for LinkPattern<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Self::from_word(input.parse()?)
    }
}

impl<R: LinkRelation> LinkPattern<R> {
    /// The pattern that one link label writes. A `!` makes it exact.
    ///
    /// `MVp -> AtLeast(MVp)`, `PP! -> Exact(PP)`
    fn from_word(word: UpperWord<'_>) -> Result<Self, SpannedError> {
        match word.text.strip_suffix('!') {
            Some(label) => TypedLinkPattern::from_label(label, word.at)
                .map(Self::Exact),
            None => TypedLinkPattern::from_label(word.text, word.at)
                .map(Self::AtLeast),
        }
    }
}

impl<M: Matching, R: LinkRelation> TypedLinkPattern<M, R> {
    /// The pattern of a label without its `!`, such as `MVp`, which starts
    /// at the byte `at`.
    fn from_label(label: &str, at: usize) -> Result<Self, SpannedError> {
        let error = |kind| SpannedError::new(at, kind);
        let subscript =
            label.trim_start_matches(|c: char| c.is_ascii_uppercase());
        let code = &label[..label.len() - subscript.len()];
        if subscript.contains(|c: char| c.is_ascii_uppercase()) {
            return Err(error(ErrorKind::Expected("a link")));
        }
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(error(ErrorKind::SubscriptTooLong));
        }
        let relation = R::from_code(code).ok_or_else(|| {
            error(ErrorKind::UnknownLink(code.to_owned()))
        })?;
        Ok(Self::new(relation, subscript))
    }
}
