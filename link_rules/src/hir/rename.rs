//! Putting a concept's walk on a rule's slots, to inline the concept.

use link_grammar::LinkRelation;

use super::{
    ConceptOrigin, ConceptOutput, ConceptSlots, Move, Path, Repeat, Slot,
    Trip, Walk,
};

/// Where a concept is called.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallSite {
    /// The caller's slot, which `@origin` reads.
    pub word: Slot,
    /// The slots the outputs become.
    pub outputs: ConceptSlots,
}

/// A checked part of a concept's walk, put on a call site to inline the
/// concept.
///
/// `@origin:words` called from slot 3, with words in slot 4, gives
/// `@3:4`
pub(crate) trait Rename {
    /// The same part on the rule's slots.
    type Renamed;

    /// The same part, called at `site`.
    fn renamed(&self, site: CallSite) -> Self::Renamed;
}

impl<T: Rename> Rename for [T] {
    type Renamed = Vec<T::Renamed>;

    fn renamed(&self, site: CallSite) -> Vec<T::Renamed> {
        self.iter().map(|part| part.renamed(site)).collect()
    }
}

impl<R: LinkRelation> Rename for Walk<R, ConceptOrigin, ConceptOutput> {
    type Renamed = Walk<R, Slot, Slot>;

    fn renamed(&self, site: CallSite) -> Walk<R, Slot, Slot> {
        Walk {
            trips: self.trips.renamed(site),
        }
    }
}

impl<R: LinkRelation> Rename for Trip<R, ConceptOrigin, ConceptOutput> {
    type Renamed = Trip<R, Slot, Slot>;

    fn renamed(&self, site: CallSite) -> Trip<R, Slot, Slot> {
        Trip {
            origin: self.origin.renamed(site),
            path: self.path.renamed(site),
        }
    }
}

/// `@origin` -> the caller's slot
impl Rename for ConceptOrigin {
    type Renamed = Slot;

    fn renamed(&self, site: CallSite) -> Slot { site.word }
}

/// `words` -> the call's `words` slot
impl Rename for ConceptOutput {
    type Renamed = Slot;

    fn renamed(&self, site: CallSite) -> Slot {
        match self {
            Self::Words => site.outputs.words,
            Self::Quantity => site.outputs.quantity,
        }
    }
}

impl<R: LinkRelation> Rename for Path<R, ConceptOutput> {
    type Renamed = Path<R, Slot>;

    fn renamed(&self, site: CallSite) -> Path<R, Slot> {
        Path(self.0.renamed(site))
    }
}

impl<R: LinkRelation> Rename for Move<R, ConceptOutput> {
    type Renamed = Move<R, Slot>;

    fn renamed(&self, site: CallSite) -> Move<R, Slot> {
        match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(output) => Move::Save(output.renamed(site)),
            Self::Repeat(repeat) => Move::Repeat(repeat.renamed(site)),
        }
    }
}

impl<R: LinkRelation> Rename for Repeat<R, ConceptOutput> {
    type Renamed = Repeat<R, Slot>;

    fn renamed(&self, site: CallSite) -> Repeat<R, Slot> {
        Repeat {
            path: self.path.renamed(site),
            quantifier: self.quantifier,
        }
    }
}
