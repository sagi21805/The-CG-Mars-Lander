//! How each part of a walk lowers, from trips down to repetitions.

use link_grammar::LinkRelation;

use super::scope::{Scope, spanned};
use crate::error::SpannedError;
use crate::hir::{Move, Path, Repeat, Trip, Walk};
use crate::syntax::Ident;

/// A part of a walk that names saved words, lowered into one that refers
/// to them as the scope `S` does, by the [`Calls`](crate::hir::Calls) on
/// the name in a rule and by
/// [`ConceptOutput`](crate::hir::ConceptOutput) in a concept. The tree
/// keeps its shape.
///
/// `^.L:subj` -> `^.L:[noun as call 0]`
pub(super) trait Lower<S> {
    /// The same part with what the scope saves to for names.
    type Lowered;

    /// The lowered part. Names are visited in the order they're written,
    /// and a name the scope can't save fails.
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

/// A walk's origins are already in their final type, so it lowers only
/// its saves.
impl<'s, S: Scope<'s>, R: LinkRelation, O: Copy> Lower<S>
    for Walk<R, O, Ident<'s>>
{
    type Lowered = Walk<R, O, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Walk<R, O, S::Name>, SpannedError> {
        self.trips.lower(scope).map(|trips| Walk { trips })
    }
}

impl<'s, S: Scope<'s>, R: LinkRelation, O: Copy> Lower<S>
    for Trip<R, O, Ident<'s>>
{
    type Lowered = Trip<R, O, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Trip<R, O, S::Name>, SpannedError> {
        Ok(Trip {
            origin: self.origin,
            path: self.path.lower(scope)?,
        })
    }
}

/// A path only saves names, so it lowers with any scope that saves.
impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Path<R, Ident<'s>> {
    type Lowered = Path<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Path<R, S::Name>, SpannedError> {
        self.0.lower(scope).map(Path)
    }
}

impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Move<R, Ident<'s>> {
    type Lowered = Move<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Move<R, S::Name>, SpannedError> {
        Ok(match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(name) => {
                Move::Save(spanned(*name, scope.save(name.text))?)
            }
            Self::Repeat(repeat) => Move::Repeat(repeat.lower(scope)?),
        })
    }
}

/// The save is inside a repetition, so it doesn't make its name surely
/// saved.
impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Repeat<R, Ident<'s>> {
    type Lowered = Repeat<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Repeat<R, S::Name>, SpannedError> {
        Ok(Repeat {
            step: self.step.clone(),
            save: self
                .save
                .map(|name| spanned(name, scope.save_nested(name.text)))
                .transpose()?,
            quantifier: self.quantifier,
        })
    }
}
