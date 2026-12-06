//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. Its types follow the grammar. A walk is trips, a trip is an
//! origin and a path, and a path is moves. The parser builds walks with
//! names. In the checked form, which the compiler reads, names are slots
//! and every concept a relation names is inlined into its rule.

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::link_pattern::LinkPattern;

/// A rule with every name lowered to a slot, and the relation it builds.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Vec<LinkPattern<R>>,
    /// The written walk.
    pub walk: Walk<R, Slot>,
    /// Which relation.
    pub relation: RelationKind,
    /// The concept of each field in order, walked after `walk`.
    pub arguments: Vec<ConceptCall<R>>,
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

impl<R: LinkRelation> ConceptCall<R> {
    /// The concept of a bare saved name. It has no walk, and its words
    /// are the ones saved to `slot`.
    ///
    /// `m` -> words `m`, no quantity
    pub(crate) fn saved(slot: Slot) -> Self {
        Self {
            walk: Walk { trips: Vec::new() },
            slots: ConceptSlots {
                words: slot,
                quantity: None,
            },
        }
    }
}

/// Where an inlined concept left its words.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptSlots {
    /// The words that name the concept.
    pub words: Slot,
    /// The words that count it, or `None` for a bare saved name, which
    /// has no count.
    pub quantity: Option<Slot>,
}

/// A block, which is trips in written order. `N` is how it refers to a
/// saved word.
#[derive(Debug)]
pub(crate) struct Walk<R: LinkRelation, N> {
    /// The trips, in written order.
    pub trips: Vec<Trip<R, N>>,
}

/// A path from an origin. The names saved at the origin are the first
/// moves of the path.
///
/// `^.L:subj->S.R` -> origin `^.L`, path `:subj`, `S.R`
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
    /// An end of the starting link. Only rules have one.
    Anchor(LinkEnd),
    /// The latest word saved to a name.
    Saved(N),
}

/// Moves in order, each from the word the one before landed on.
#[derive(Debug)]
pub(crate) struct Path<R: LinkRelation, N>(pub Vec<Move<R, N>>);

impl<R: LinkRelation, N> Path<R, N> {
    /// `paths` one after the other.
    pub(crate) fn joined(paths: impl IntoIterator<Item = Self>) -> Self {
        Self(paths.into_iter().flat_map(|path| path.0).collect())
    }

    /// One of `alternatives`, in priority order, or the alternative
    /// itself when there is one.
    pub(crate) fn choice(alternatives: Vec<Self>) -> Self {
        match <[Self; 1]>::try_from(alternatives) {
            Ok([alternative]) => alternative,
            Err(alternatives) => Self(vec![Move::Choice(alternatives)]),
        }
    }

    /// This path, repeated as `quantifier` says.
    pub(crate) fn repeated(self, quantifier: Quantifier) -> Self {
        Self(vec![Move::Repeat {
            path: self,
            quantifier,
        }])
    }
}

/// One move of a path, as a regex over a linkage's links.
#[derive(Debug)]
pub(crate) enum Move<R: LinkRelation, N> {
    /// Follows one link from the current word.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: LinkEnd,
    },
    /// Saves the current word to a name.
    Save(N),
    /// Two or more alternatives, in priority order.
    Choice(Vec<Path<R, N>>),
    /// Greedy repetition.
    Repeat {
        /// What repeats.
        path: Path<R, N>,
        /// How many times.
        quantifier: Quantifier,
    },
}

/// A checked part of a walk whose slots can be replaced, to inline a
/// concept.
///
/// `@head:words` with head -> 3, words -> 4 gives `@3:4`
pub(crate) trait Rename {
    /// The same part with every slot replaced by `rename`'s.
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self;
}

impl<T: Rename> Rename for Vec<T> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        self.iter().map(|part| part.renamed(rename)).collect()
    }
}

impl<R: LinkRelation> Rename for Walk<R, Slot> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        Self {
            trips: self.trips.renamed(rename),
        }
    }
}

impl<R: LinkRelation> Rename for Trip<R, Slot> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        Self {
            origin: self.origin.renamed(rename),
            path: self.path.renamed(rename),
        }
    }
}

impl Rename for Origin<Slot> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        match *self {
            Self::Anchor(end) => Self::Anchor(end),
            Self::Saved(slot) => Self::Saved(rename(slot)),
        }
    }
}

impl<R: LinkRelation> Rename for Path<R, Slot> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        Self(self.0.renamed(rename))
    }
}

impl<R: LinkRelation> Rename for Move<R, Slot> {
    fn renamed(&self, rename: &impl Fn(Slot) -> Slot) -> Self {
        match self {
            Self::Step { link, end } => Self::Step {
                link: *link,
                end: *end,
            },
            Self::Save(slot) => Self::Save(rename(*slot)),
            Self::Choice(alternatives) => {
                Self::Choice(alternatives.renamed(rename))
            }
            Self::Repeat { path, quantifier } => Self::Repeat {
                path: path.renamed(rename),
                quantifier: *quantifier,
            },
        }
    }
}

/// Which end of a link a step lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkEnd {
    /// `.L`, the link's left word.
    Left,
    /// `.R`, the link's right word.
    Right,
}

/// How many times something repeats, written `?`, `*`, `+` or `{n,m}`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quantifier {
    /// The fewest repetitions that match.
    pub min: u32,
    /// The most repetitions, or `None` for no limit.
    pub max: Option<u32>,
}

impl Quantifier {
    /// From none to `max` times.
    pub(crate) const fn at_most(max: u32) -> Self {
        Self {
            min: 0,
            max: Some(max),
        }
    }

    /// `min` times or more.
    pub(crate) const fn at_least(min: u32) -> Self {
        Self { min, max: None }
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
