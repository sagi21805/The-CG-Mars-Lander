//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves, each a step, a save or a
//! repetition. The parser builds walks with names. In the checked
//! form, which the compiler reads, a rule's names are slots, a concept
//! saves to its [`ConceptOutput`]s, and every concept a relation names
//! is inlined into its rule, starting at the caller's slot and saving to
//! the call's [`Capture`]s.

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
    /// How many slots the walk uses, the anchor's included.
    pub slots: u16,
}

/// A concept inlined into a rule.
#[derive(Debug)]
pub(crate) struct ConceptCall<R: LinkRelation> {
    /// The concept's walk, starting at the caller's slot and saving to
    /// the call's captures.
    pub walk: Walk<R, Slot, Capture>,
    /// The call, which names its captures.
    pub id: CallId,
}

/// A place in a rule's walk that holds one word, so the matcher never
/// compares strings. The first two hold the starting link's sides, and
/// the rest the rule's names.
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

    /// The position in the walk's slots.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }
}

/// `^.L` -> slot 0, `^.R` -> slot 1
impl From<AnchorOrigin> for Slot {
    fn from(AnchorOrigin(side): AnchorOrigin) -> Self {
        Self::anchor(side)
    }
}

/// A concept call's position in its rule, in field order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CallId(u16);

impl CallId {
    /// The call at `index`.
    pub(crate) fn new(index: u16) -> Self { Self(index) }
}

/// One output of one concept call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Capture {
    /// The call.
    pub call: CallId,
    /// Which of its outputs.
    pub output: ConceptOutput,
}
