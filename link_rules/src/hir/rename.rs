//! Putting a concept's walk on a rule's slots, to inline the concept.

use link_grammar::LinkRelation;

use super::{
    ConceptParameters, Move, Origin, Path, Repeat, Slot, Trip, Walk,
};

/// A checked part of a concept's walk, put on a rule's slots to inline
/// the concept.
///
/// `@head:words` with head -> 3, words -> 4 gives `@3:4`
pub(crate) trait Rename {
    /// The same part on the rule's slots.
    type Renamed;

    /// The same part with every name replaced by `rename`'s slot.
    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Self::Renamed;
}

impl<T: Rename> Rename for [T] {
    type Renamed = Vec<T::Renamed>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Vec<T::Renamed> {
        self.iter().map(|part| part.renamed(rename)).collect()
    }
}

impl<R: LinkRelation> Rename for Walk<R, ConceptParameters> {
    type Renamed = Walk<R, Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Walk<R, Slot> {
        Walk {
            trips: self.trips.renamed(rename),
        }
    }
}

impl<R: LinkRelation> Rename for Trip<R, ConceptParameters> {
    type Renamed = Trip<R, Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Trip<R, Slot> {
        Trip {
            origin: self.origin.renamed(rename),
            path: self.path.renamed(rename),
        }
    }
}

impl Rename for Origin<ConceptParameters> {
    type Renamed = Origin<Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Origin<Slot> {
        match *self {
            Self::Anchor(side) => Origin::Anchor(side),
            Self::Saved(name) => Origin::Saved(rename(name)),
        }
    }
}

impl<R: LinkRelation> Rename for Path<R, ConceptParameters> {
    type Renamed = Path<R, Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Path<R, Slot> {
        Path(self.0.renamed(rename))
    }
}

impl<R: LinkRelation> Rename for Move<R, ConceptParameters> {
    type Renamed = Move<R, Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Move<R, Slot> {
        match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(name) => Move::Save(rename(*name)),
            Self::Repeat(repeat) => Move::Repeat(repeat.renamed(rename)),
        }
    }
}

impl<R: LinkRelation> Rename for Repeat<R, ConceptParameters> {
    type Renamed = Repeat<R, Slot>;

    fn renamed(
        &self,
        rename: &impl Fn(ConceptParameters) -> Slot,
    ) -> Repeat<R, Slot> {
        Repeat {
            path: self.path.renamed(rename),
            quantifier: self.quantifier,
        }
    }
}
