//! How each part of a walk lowers, from trips down to repetitions.

use link_grammar::LinkRelation;

use super::scope::{PathScope, ReadName, Scope};
use crate::error::SpannedError;
use crate::hir::{Move, Origin, Path, Repeat, Trip, Walk};
use crate::syntax::Ident;

/// A part of a walk that names saved words, lowered into one that refers
/// to them as the scope `S` does, by slot in a rule and by
/// [`ConceptParameters`] in a concept. The tree keeps its shape.
///
/// `@head:words` -> `@0:1`
pub(super) trait Lower<S> {
    /// The same part with slots for names.
    type Lowered;

    /// The lowered part. Names are visited in the order they're written,
    /// and a name used before it is saved fails.
    fn lower(&self, scope: &mut S) -> Result<Self::Lowered, SpannedError>;
}

impl<S, T: Lower<S>> Lower<S> for [T] {
    type Lowered = Vec<T::Lowered>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Vec<T::Lowered>, SpannedError> {
        self.iter().map(|part| part.lower(scope)).collect()
    }
}

/// A walk's trips start at origins, which read names, so it lowers with a
/// whole scope.
impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Walk<R, Ident<'s>> {
    type Lowered = Walk<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Walk<R, S::Name>, SpannedError> {
        self.trips.lower(scope).map(|trips| Walk { trips })
    }
}

impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Trip<R, Ident<'s>> {
    type Lowered = Trip<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Trip<R, S::Name>, SpannedError> {
        Ok(Trip {
            origin: self.origin.lower(scope)?,
            path: self.path.lower(scope)?,
        })
    }
}

impl<'s, S: Scope<'s>> Lower<S> for Origin<Ident<'s>> {
    type Lowered = Origin<S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Origin<S::Name>, SpannedError> {
        match *self {
            Self::Anchor(side) => Ok(Origin::Anchor(side)),
            Self::Saved(name) => scope.read_name(name).map(Origin::Saved),
        }
    }
}

/// A path only saves names, so it lowers with any scope that saves.
impl<'s, S: PathScope<'s>, R: LinkRelation> Lower<S>
    for Path<R, Ident<'s>>
{
    type Lowered = Path<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Path<R, S::Name>, SpannedError> {
        self.0.lower(scope).map(Path)
    }
}

impl<'s, S: PathScope<'s>, R: LinkRelation> Lower<S>
    for Move<R, Ident<'s>>
{
    type Lowered = Move<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Move<R, S::Name>, SpannedError> {
        Ok(match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(name) => Move::Save(scope.save(*name)?),
            Self::Repeat(repeat) => Move::Repeat(repeat.lower(scope)?),
        })
    }
}

/// The path lowers with the scope seen from inside a repetition.
impl<'s, S: PathScope<'s>, R: LinkRelation> Lower<S>
    for Repeat<R, Ident<'s>>
{
    type Lowered = Repeat<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Repeat<R, S::Name>, SpannedError> {
        Ok(Repeat {
            path: self.path.lower(&mut scope.nested())?,
            quantifier: self.quantifier,
        })
    }
}
