//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves, each a step, a save or a
//! repetition. The parser builds walks with names. In the checked
//! form, which the compiler reads, a concept's names are its
//! [`ConceptParameters`], a rule's names are slots, and every concept a
//! relation names is inlined into its rule.

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

use crate::link_pattern::Links;

/// A rule with every name lowered to a slot, and the relation it builds.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The written walk.
    pub walk: Walk<R, Slot>,
    /// The relation, with the concept of each field, walked after `walk`
    /// in field order.
    pub relation: ConceptualRelation<ConceptCall<R>>,
    /// How many slots the rule uses, its concepts' included, to size its
    /// captures.
    pub slots: u16,
}

/// A concept inlined into a rule, with the slots its walk saves to.
#[derive(Debug)]
pub(crate) struct ConceptCall<R: LinkRelation> {
    /// The concept's walk on the rule's slots, with the caller's word as
    /// its parameter.
    pub walk: Walk<R, Slot>,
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

/// A block, which is trips in written order. `N` is how it refers to a
/// saved word.
#[derive(Debug)]
pub(crate) struct Walk<R: LinkRelation, N> {
    /// The trips, in written order.
    pub trips: Vec<Trip<R, N>>,
}

/// A path from an origin. The name saved at the origin, if any, is the
/// first move of the path.
///
/// `^.L:subj->[S].R` -> origin `^.L`, path `:subj`, `[S].R`
#[derive(Debug)]
pub(crate) struct Trip<R: LinkRelation, N> {
    /// The word the trip starts at.
    pub origin: Origin<N>,
    /// The moves from there.
    pub path: Path<R, N>,
}

/// Where a trip starts.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin<N> {
    /// A side of the starting link. Only rules have one.
    Anchor(LinkSide),
    /// The latest word saved to a name. Only concepts have one, at their
    /// parameter.
    Saved(N),
}

/// Moves in order, each from the word the one before landed on.
#[derive(Debug)]
pub(crate) struct Path<R: LinkRelation, N>(pub Vec<Move<R, N>>);

impl<R: LinkRelation, N> Path<R, N> {
    /// Whether the path can finish without taking a step.
    pub(crate) fn may_stay(&self) -> bool {
        self.0.iter().all(|step| match step {
            Move::Step(_) => false,
            Move::Save(_) => true,
            Move::Repeat(repeat) => repeat.may_stay(),
        })
    }

    /// Whether some step of the path, repeated ones included, lands on
    /// `side`.
    pub(crate) fn steps_to(&self, side: LinkSide) -> bool {
        self.0.iter().any(|step| match step {
            Move::Step(step) => step.side == side,
            Move::Save(_) => false,
            Move::Repeat(repeat) => repeat.path.steps_to(side),
        })
    }
}

impl<R: LinkRelation, N> IntoIterator for Path<R, N> {
    type IntoIter = std::vec::IntoIter<Move<R, N>>;
    type Item = Move<R, N>;

    fn into_iter(self) -> Self::IntoIter { self.0.into_iter() }
}

impl<R: LinkRelation, N> FromIterator<Move<R, N>> for Path<R, N> {
    fn from_iter<I: IntoIterator<Item = Move<R, N>>>(moves: I) -> Self {
        Self(moves.into_iter().collect())
    }
}

/// One move of a path, as a regex over a linkage's links.
#[derive(Debug)]
pub(crate) enum Move<R: LinkRelation, N> {
    /// Follows one link from the current word.
    Step(Step<R>),
    /// Saves the current word to a name.
    Save(N),
    /// Takes a path again and again.
    Repeat(Repeat<R, N>),
}

/// Follows a link that matches one of `links` from the current word, and
/// lands on its `side`. The links are tried in list order.
///
/// `[G | AN].L`
#[derive(Debug, Clone)]
pub(crate) struct Step<R: LinkRelation> {
    /// The labels the link may match, in priority order.
    pub links: Links<R>,
    /// The side of the link to land on.
    pub side: LinkSide,
}

/// Greedy repetition.
///
/// `([NN].L:quantity)*`
#[derive(Debug)]
pub(crate) struct Repeat<R: LinkRelation, N> {
    /// What repeats.
    pub path: Path<R, N>,
    /// How many times.
    pub quantifier: Quantifier,
}

impl<R: LinkRelation, N> Repeat<R, N> {
    /// Whether the repetition can finish without taking a step.
    fn may_stay(&self) -> bool {
        match self.quantifier {
            Quantifier::Optional | Quantifier::Star => true,
            Quantifier::Plus => self.path.may_stay(),
        }
    }
}

/// What a concept's walk names, its input and its outputs. A call
/// replaces each with a slot of the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConceptParameters {
    /// The caller's word, named by the concept's parameter.
    Parameter,
    /// `words`, the words that name the concept.
    Words,
    /// `quantity`, the words that count it.
    Quantity,
}

/// An output, `words` or `quantity`, by its name. The parameter has no
/// fixed name, so it never parses. The error gives the name back.
impl<'a> TryFrom<&'a str> for ConceptParameters {
    type Error = &'a str;

    fn try_from(name: &'a str) -> Result<Self, &'a str> {
        match name {
            "words" => Ok(Self::Words),
            "quantity" => Ok(Self::Quantity),
            _ => Err(name),
        }
    }
}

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

/// Which side of a link a step lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkSide {
    /// `.L`, the link's left word.
    Left,
    /// `.R`, the link's right word.
    Right,
}

/// How many times a path repeats.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Quantifier {
    /// `?`, at most once.
    Optional,
    /// `*`, any number of times.
    Star,
    /// `+`, at least once.
    Plus,
}

impl Quantifier {
    /// Whether the path may run more than once. `?` runs at most once,
    /// so its path can't loop.
    pub(crate) fn loops(self) -> bool {
        match self {
            Self::Optional => false,
            Self::Star | Self::Plus => true,
        }
    }
}

/// A saved name as a number, so the matcher never compares strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Slot(pub u16);

impl Slot {
    /// The slot at `index`.
    pub(crate) fn new(index: usize) -> Self {
        Self(
            u16::try_from(index)
                .expect("a rule saves fewer than 65536 names"),
        )
    }

    /// The position among the captures.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }
}
