//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves, each a step, a save or a
//! repetition. The parser builds walks with names. In the checked
//! form, which the compiler reads, a rule's names are slots, a concept
//! saves to its [`ConceptOutput`]s, and every concept a relation names
//! is inlined into its rule, starting at the caller's slot.

mod concept;
mod link_pattern;
mod rename;
mod walk;

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

pub(crate) use concept::{ConceptOrigin, ConceptOutput};
pub(crate) use link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS, TypedLinkPattern,
};
pub(crate) use rename::{CallSite, Rename};
pub(crate) use walk::{
    AnchorOrigin, LinkSide, Move, Path, Quantifier, Repeat, Step, Trip,
    Walk,
};

/// A rule with every name lowered to a slot, and the relation it builds.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The written walk.
    pub walk: Walk<R, AnchorOrigin, Slot>,
    /// The relation, with the concept of each field, walked after `walk`
    /// in field order.
    pub relation: ConceptualRelation<ConceptCall<R>>,
}

/// A concept inlined into a rule, with the slots its walk saves to.
#[derive(Debug)]
pub(crate) struct ConceptCall<R: LinkRelation> {
    /// The concept's walk on the rule's slots, starting at the caller's
    /// slot.
    pub walk: Walk<R, Slot, Slot>,
    /// Where the walk leaves the concept's words.
    pub slots: ConceptSlots,
}

/// Where an inlined concept left its words.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptSlots {
    /// The words that name the concept.
    pub words: Slot,
    /// The words that count it.
    pub quantity: Slot,
}

/// A saved name as a number, so the matcher never compares strings. The
/// first two hold the starting link's sides, and the rest the rule's
/// names and its concepts' outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Slot(pub u16);

impl Slot {
    /// The slot at `index`.
    fn new(index: usize) -> Self {
        Self(
            u16::try_from(index)
                .expect("a rule saves fewer than 65534 names"),
        )
    }

    /// The slot that holds `side` of the starting link, filled before
    /// the walk starts.
    pub(crate) fn anchor(side: LinkSide) -> Self {
        match side {
            LinkSide::Left => Self(0),
            LinkSide::Right => Self(1),
        }
    }

    /// The slot of a rule's `index`th name, after the anchor's two.
    pub(crate) fn named(index: usize) -> Self { Self::new(index + 2) }
}

/// `^.L` -> slot 0, `^.R` -> slot 1
impl From<AnchorOrigin> for Slot {
    fn from(AnchorOrigin(side): AnchorOrigin) -> Self {
        Self::anchor(side)
    }
}
