//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves, each a step, a save or a
//! repetition. The parser builds walks with names. In the checked
//! form, which the compiler reads, a rule's save is the [`Calls`] the
//! relation makes on that name, a concept saves to its
//! [`ConceptOutput`]s, and each concept is kept once, which a call names
//! by its [`ConceptIndex`].

mod concept;
mod link_pattern;
mod walk;

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

pub(crate) use concept::{ConceptOrigin, ConceptOutput};
pub(crate) use link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS, TypedLinkPattern,
};
pub(crate) use walk::{
    AnchorOrigin, LinkSide, Move, Path, Quantifier, Repeat, Step, Trip,
    Walk,
};

/// A checked file, with each concept once and the rules that call them.
#[derive(Debug)]
pub(crate) struct CheckedFile<R: LinkRelation> {
    /// Each concept's walk, by [`ConceptIndex`].
    pub concepts: Vec<Walk<R, ConceptOrigin, ConceptOutput>>,
    /// The rules, in file order.
    pub rules: Vec<Rule<R>>,
}

/// A rule with every save lowered to the calls it makes, and the
/// relation it builds.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The written walk.
    pub walk: Walk<R, AnchorOrigin, Calls>,
    /// The call whose words make each field's concept. Its arity is how
    /// many calls the rule makes.
    pub output: ConceptualRelation<CallId>,
}

/// The concepts a save calls, in field order. Empty when the relation
/// doesn't read the name.
///
/// `:subj` in `Agent(noun(subj), verb(v))` -> `[noun as call 0]`
#[derive(Debug)]
pub(crate) struct Calls(pub Vec<ConceptCall>);

/// A call of a concept, which fills one field of the relation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptCall {
    /// The concept.
    pub concept: ConceptIndex,
    /// The field its words fill.
    pub id: CallId,
}

/// A concept call's field, by its position in field order.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallId(u16);

impl CallId {
    /// The call that fills field `index`.
    pub(crate) fn new(index: u16) -> Self { Self(index) }

    /// The position in the relation's fields.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }
}

/// A concept's position in the file, in declaration order.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptIndex(u16);

impl ConceptIndex {
    /// The concept at `index`.
    pub(crate) fn new(index: usize) -> Self {
        Self(
            u16::try_from(index)
                .expect("a file declares fewer than 65536 concepts"),
        )
    }

    /// The position in the file's concepts.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }
}
