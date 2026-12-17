//! Putting a concept's walk on a call's slot and captures, to inline the
//! concept.

use link_grammar::LinkRelation;

use super::{
    CallId, Capture, ConceptOrigin, ConceptOutput, Move, Path, Repeat,
    Slot, Trip, Walk,
};

/// Where a concept is called.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallSite {
    /// The caller's slot, which `@origin` reads.
    pub word: Slot,
    /// The call, whose captures the outputs become.
    pub call: CallId,
}

/// A checked part of a concept's walk, put on a call site to inline the
/// concept.
///
/// `@origin:words` called from slot 3 as call 1 gives
/// `@3:(1, words)`
pub(crate) trait Rename {
    /// The same part, starting at the caller's slot and saving to the
    /// call's captures.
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
    type Renamed = Walk<R, Slot, Capture>;

    fn renamed(&self, site: CallSite) -> Walk<R, Slot, Capture> {
        Walk {
            trips: self.trips.renamed(site),
        }
    }
}

impl<R: LinkRelation> Rename for Trip<R, ConceptOrigin, ConceptOutput> {
    type Renamed = Trip<R, Slot, Capture>;

    fn renamed(&self, site: CallSite) -> Trip<R, Slot, Capture> {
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

/// `words` -> the call's `words`
impl Rename for ConceptOutput {
    type Renamed = Capture;

    fn renamed(&self, site: CallSite) -> Capture {
        Capture {
            call: site.call,
            output: *self,
        }
    }
}

impl<R: LinkRelation> Rename for Path<R, ConceptOutput> {
    type Renamed = Path<R, Capture>;

    fn renamed(&self, site: CallSite) -> Path<R, Capture> {
        Path(self.0.renamed(site))
    }
}

impl<R: LinkRelation> Rename for Move<R, ConceptOutput> {
    type Renamed = Move<R, Capture>;

    fn renamed(&self, site: CallSite) -> Move<R, Capture> {
        match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(output) => Move::Save(output.renamed(site)),
            Self::Repeat(repeat) => Move::Repeat(repeat.renamed(site)),
        }
    }
}

impl<R: LinkRelation> Rename for Repeat<R, ConceptOutput> {
    type Renamed = Repeat<R, Capture>;

    fn renamed(&self, site: CallSite) -> Repeat<R, Capture> {
        Repeat {
            step: self.step.clone(),
            save: self.save.map(|output| output.renamed(site)),
            quantifier: self.quantifier,
        }
    }
}
