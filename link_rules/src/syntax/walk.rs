//! A walk, read straight into the HIR's [`Walk`], with its origins in
//! their final type and names where the saves go.

use std::iter::once;

use link_grammar::LinkRelation;

use super::stream::{Braced, Parse, ParseStream, Punctuated};
use super::token::Ident;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    AnchorOrigin, ConceptOrigin, LinkSide, Move, Path, Quantifier, Repeat,
    Step, Trip, Walk,
};

/// `"{" trip { "," trip } "}"`, whose trips start at an `O`.
pub(super) fn block<'s, R: LinkRelation, O: Parse<'s>>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<R, O, Ident<'s>>, SpannedError> {
    let Braced(trips) = Braced::parse_with(input, |input| {
        Punctuated::<_, Token![,]>::parse_with(input, trip::<R, O>)
    })?;
    Ok(Walk {
        trips: trips.into_iter().collect(),
    })
}

/// `origin [ ":" name ] { "->" item }`, starting at an `O`.
fn trip<'s, R: LinkRelation, O: Parse<'s>>(
    input: &mut ParseStream<'s>,
) -> Result<Trip<R, O, Ident<'s>>, SpannedError> {
    let origin = input.parse()?;
    let mut path = Path(Vec::new());
    if input.eat::<Token![:]>() {
        path.0.push(Move::Save(input.parse()?));
    }
    while input.eat::<Token![->]>() {
        path.0.extend(item(input)?);
    }
    Ok(Trip { origin, path })
}

/// `"^" side`, the only origin a rule has, because it reads saved words
/// only through the concepts its relation calls.
impl<'s> Parse<'s> for AnchorOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![^]>()?;
        input.parse().map(Self)
    }
}

/// `"@" "origin"`, the only origin a concept has, because it has no
/// starting link.
impl<'s> Parse<'s> for ConceptOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.peek::<Token![^]>() {
            return Err(input.error(ErrorKind::AnchorInConcept));
        }
        input.parse::<Token![@]>()?;
        let name: Ident = input.parse()?;
        (name.text == "origin").then_some(Self).ok_or_else(|| {
            let kind = ErrorKind::ConceptOrigin(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }
}

/// `step [ ":" name ] [ quantifier ]`. A quantifier repeats the save too.
///
/// `[X].L:a*` -> `Repeat { step: [X].L, save: Some(a), quantifier: Star }`
fn item<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    let step = input.parse()?;
    let save = input
        .eat::<Token![:]>()
        .then(|| input.parse())
        .transpose()?;
    Ok(match input.parse::<Option<Quantifier>>()? {
        Some(quantifier) => Path(vec![Move::Repeat(Repeat {
            step,
            save,
            quantifier,
        })]),
        None => {
            once(Move::Step(step)).chain(save.map(Move::Save)).collect()
        }
    })
}

/// `links side`
impl<'s, R: LinkRelation> Parse<'s> for Step<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Ok(Self {
            links: input.parse()?,
            side: input.parse()?,
        })
    }
}

/// `"?" | "*"`, if one comes next.
impl<'s> Parse<'s> for Option<Quantifier> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![?]>() {
            return Ok(Some(Quantifier::Optional));
        }
        if input.eat::<Token![*]>() {
            return Ok(Some(Quantifier::Star));
        }
        Ok(None)
    }
}

/// `".L" | ".R"`
impl<'s> Parse<'s> for LinkSide {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![.L]>() {
            return Ok(Self::Left);
        }
        if input.eat::<Token![.R]>() {
            return Ok(Self::Right);
        }
        Err(input.error(ErrorKind::Expected("`.L` or `.R`")))
    }
}
