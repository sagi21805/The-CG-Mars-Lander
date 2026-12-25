//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves, each a step, a save or a
//! repetition. The parser reads a file straight into this checked
//! form, which the compiler reads. A rule saves to a [`Slot`], a concept
//! saves to its [`ConceptOutput`]s, and each concept is kept once, which
//! a call names by its [`ConceptIndex`].

mod link_pattern;

use conceptual_graphs::ConceptualRelation;
use link_grammar::{LinkRelation, LinkSide};

use crate::valid_range::valid_range;

pub(crate) use link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS,
};

/// A checked file, with each concept once and the rules that call them.
#[derive(Debug)]
pub(crate) struct File<R: LinkRelation> {
    /// Each concept's walk, by [`ConceptIndex`].
    pub concepts: Vec<Walk<R, ConceptOrigin, ConceptOutput>>,
    /// The rules, in file order.
    pub rules: Vec<Rule<R>>,
}

/// A rule with every save resolved to its slot, and the relation it
/// builds.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The rules above that this rule gives way to, in written order.
    pub unless: Vec<RuleIndex>,
    /// The written walk.
    pub walk: Walk<R, AnchorOrigin, Slot>,
    /// The call whose words make each field's concept.
    pub output: ConceptualRelation<ConceptCall>,
    /// How many names the walk saves.
    pub slots: usize,
}

/// A block, which is trips in written order. `O` is where a trip may
/// start, and `S` is what a save writes.
#[derive(Debug)]
pub(crate) struct Walk<R: LinkRelation, O, S> {
    /// The trips, in written order.
    pub trips: Vec<Trip<R, O, S>>,
}

/// A path from an origin. The name saved at the origin, if any, is the
/// first move of the path.
///
/// `^.L:subj->[S].R` -> origin `^.L`, path `:subj`, `[S].R`
#[derive(Debug)]
pub(crate) struct Trip<R: LinkRelation, O, S> {
    /// The word the trip starts at.
    pub origin: O,
    /// The moves from there.
    pub path: Path<R, S>,
}

/// `^.L` or `^.R`, a side of the starting link. Only a rule's trips start
/// there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AnchorOrigin(pub LinkSide);

/// Moves in order, each from the word the one before landed on.
#[derive(Debug)]
pub(crate) struct Path<R: LinkRelation, N>(pub Vec<Move<R, N>>);

/// One move of a path, as a regex over a linkage's links.
#[derive(Debug)]
pub(crate) enum Move<R: LinkRelation, N> {
    /// Follows one link from the current word.
    Step(Step<R>),
    /// Saves the current word to a name.
    Save(N),
    /// Goes on only from one of these words.
    Test(Words),
    /// Takes a step again and again.
    Repeat(Repeat<R, N>),
}

/// The words that a test accepts, as the sentence writes them.
///
/// `("can" | "may")`
#[derive(Debug, Clone)]
pub(crate) struct Words(pub Vec<String>);

/// Follows the first link from the current word that matches one of
/// `links`, and lands on its `side`. The patterns are tried in list
/// order, then the word's links in linkage order.
///
/// `[G | AN].L`
#[derive(Debug, Clone)]
pub(crate) struct Step<R: LinkRelation> {
    /// The labels the link may match, in priority order.
    pub links: Links<R>,
    /// The side of the link to land on.
    pub side: LinkSide,
}

/// One step, taken while a link matches, at most once for `?`, and at
/// least once for `+`.
///
/// `[NN].L:quantity*`
#[derive(Debug)]
pub(crate) struct Repeat<R: LinkRelation, N> {
    /// The step that repeats.
    pub step: Step<R>,
    /// Where each pass saves the word it lands on.
    pub save: Option<N>,
    /// How many times.
    pub quantifier: Quantifier,
}

/// How many times a step repeats.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Quantifier {
    /// `?`, at most once.
    Optional,
    /// `*`, any number of times.
    Star,
    /// `+`, once, then any number of times.
    Plus,
}

/// `@origin`, the caller's word, where each of a concept's trips starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptOrigin;

/// What a concept collects words into. A call adds each word saved to
/// it to the call's captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConceptOutput {
    /// `words`, the words that name the concept.
    Words,
    /// `quantity`, the words that count it.
    Quantity,
}

/// An output by its name. The error gives the name back.
impl<'a> TryFrom<&'a str> for ConceptOutput {
    type Error = &'a str;

    fn try_from(name: &'a str) -> Result<Self, &'a str> {
        match name {
            "words" => Ok(Self::Words),
            "quantity" => Ok(Self::Quantity),
            _ => Err(name),
        }
    }
}

valid_range! {
    /// Where a rule keeps a saved word, by the order the walk saves
    /// names.
    ///
    /// `^.L:subj, ^.R:v` -> `subj` is slot 0, `v` is slot 1
    pub(crate) struct Slot(u16 is 0..=0x7FFF);
}

impl Slot {
    /// The slot at `index`.
    pub(crate) fn new(index: usize) -> Self {
        u16::try_from(index)
            .ok()
            .and_then(Self::checked)
            .expect("a rule saves fewer than 32768 names")
    }

    /// The position in the rule's saved words.
    pub(crate) fn index(self) -> usize { usize::from(self.get()) }
}

/// A call of a concept from a saved word, which fills one field of the
/// relation.
///
/// `noun(subj)` with `subj` in slot 0 -> `noun from slot 0`
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptCall {
    /// The concept.
    pub concept: ConceptIndex,
    /// The slot of the word it starts from.
    pub slot: Slot,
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

/// A rule's position in the file, in declaration order.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RuleIndex(u16);

impl RuleIndex {
    /// The rule at `index`.
    pub(crate) fn new(index: usize) -> Self {
        Self(
            u16::try_from(index)
                .expect("a file declares fewer than 65536 rules"),
        )
    }

    /// The position in the file's rules.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }
}
