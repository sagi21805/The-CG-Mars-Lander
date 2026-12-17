//! A walk, read straight into the HIR's [`Walk`], with names where the
//! slots go.

use link_grammar::LinkRelation;

use super::stream::{
    Braced, Parenthesized, Parse, ParseStream, Punctuated,
};
use super::token::Ident;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    LinkSide, Move, Origin, Path, Quantifier, Repeat, Step, Trip, Walk,
};

/// `"{" trip { "," trip } "}"`, whose trips start at an `O`.
pub(super) fn block<
    's,
    R: LinkRelation,
    O: Parse<'s> + Into<Origin<Ident<'s>>>,
>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<R, Ident<'s>>, SpannedError> {
    let Braced(trips) = Braced::parse_with(input, |input| {
        Punctuated::<_, Token![,]>::parse_with(input, trip::<R, O>)
    })?;
    Ok(Walk {
        trips: trips.into_iter().collect(),
    })
}

/// `origin [ ":" name ] [ "->" sequence ]`, starting at an `O`.
fn trip<'s, R: LinkRelation, O: Parse<'s> + Into<Origin<Ident<'s>>>>(
    input: &mut ParseStream<'s>,
) -> Result<Trip<R, Ident<'s>>, SpannedError> {
    let origin = input.parse::<O>()?.into();
    let mut path = Path(Vec::new());
    if input.eat::<Token![:]>() {
        path.0.push(Move::Save(input.parse()?));
    }
    if input.eat::<Token![->]>() {
        path.0.extend(sequence(input)?);
    }
    Ok(Trip { origin, path })
}

/// `"^" side`, the only origin a rule has, because it reads saved words
/// only through the concepts its relation calls.
pub(super) struct AnchorOrigin(LinkSide);

impl<'s> Parse<'s> for AnchorOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![^]>()?;
        input.parse().map(Self)
    }
}

impl From<AnchorOrigin> for Origin<Ident<'_>> {
    fn from(AnchorOrigin(side): AnchorOrigin) -> Self {
        Self::Anchor(side)
    }
}

/// `"@" name`, the only origin a concept has, because it has no starting
/// link.
pub(super) struct SavedOrigin<'s>(Ident<'s>);

impl<'s> Parse<'s> for SavedOrigin<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.peek::<Token![^]>() {
            return Err(input.error(ErrorKind::AnchorInConcept));
        }
        input.parse::<Token![@]>()?;
        input.parse().map(Self)
    }
}

impl<'s> From<SavedOrigin<'s>> for Origin<Ident<'s>> {
    fn from(SavedOrigin(name): SavedOrigin<'s>) -> Self {
        Self::Saved(name)
    }
}

/// `item { "->" item }`
fn sequence<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    Punctuated::<_, Token![->]>::parse_with(input, item)
        .map(|items| items.into_iter().flatten().collect())
}

/// `atom [ ":" name ] [ quantifier ]`
fn item<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    atom(input)?.with_postfixes(input)
}

/// `step | group`, where a group is `"(" sequence ")"`. A group is its
/// own path, as `(a)` is `a`.
fn atom<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    if let Some(step) = input.parse()? {
        return Ok(Path(vec![Move::Step(step)]));
    }
    if let Some(Parenthesized(path)) =
        Parenthesized::parse_optional_with(input, sequence)?
    {
        return Ok(path);
    }
    Err(input.error(ErrorKind::Expected("`[` or `(`")))
}

/// `links side`, if a `[` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Step<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Some(links) = input.parse()? else {
            return Ok(None);
        };
        let side = input.parse()?;
        Ok(Some(Step { links, side }))
    }
}

impl<'s, R: LinkRelation> Path<R, Ident<'s>> {
    /// This path with the save and the quantifier that may follow it.
    /// The quantifier repeats the save too.
    ///
    /// `x:a*` -> `(x:a)*`
    fn with_postfixes(
        mut self,
        input: &mut ParseStream<'s>,
    ) -> Result<Self, SpannedError> {
        if input.eat::<Token![:]>() {
            self.0.push(Move::Save(input.parse()?));
        }
        let at = input.next_at();
        let Some(quantifier) = input.parse::<Option<Quantifier>>()? else {
            return Ok(self);
        };
        if quantifier.loops() {
            if self.may_stay() {
                return Err(SpannedError::new(
                    at,
                    ErrorKind::RepeatWithoutStep,
                ));
            }
            if self.steps_to(LinkSide::Left)
                && self.steps_to(LinkSide::Right)
            {
                return Err(SpannedError::new(
                    at,
                    ErrorKind::RepeatBothSides,
                ));
            }
        }
        Ok(Path(vec![Move::Repeat(Repeat {
            path: self,
            quantifier,
        })]))
    }
}

/// `"?" | "*" | "+"`, if one comes next.
impl<'s> Parse<'s> for Option<Quantifier> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![?]>() {
            return Ok(Some(Quantifier::Optional));
        }
        if input.eat::<Token![*]>() {
            return Ok(Some(Quantifier::Star));
        }
        if input.eat::<Token![+]>() {
            return Ok(Some(Quantifier::Plus));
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
