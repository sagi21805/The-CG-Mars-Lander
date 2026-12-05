//! The tree form of a rules file, as `regex-syntax`'s `Hir` is for a
//! regex. The parser builds walks with names. In the checked form, which
//! the compiler reads, names are slots and every concept a relation names
//! is inlined into its branch.

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::link_pattern::LinkPattern;

/// A rule with every name resolved.
#[derive(Debug)]
pub(crate) struct Rule<R: LinkRelation> {
    /// The patterns a starting link may match.
    pub anchor: Vec<LinkPattern<R>>,
    /// The alternatives, in priority order.
    pub branches: Vec<Branch<R>>,
}

/// One way a rule can match, and what it then builds.
#[derive(Debug)]
pub(crate) struct Branch<R: LinkRelation> {
    /// The written walk, then the walk of each concept the relation
    /// names.
    pub path: Hir<R>,
    /// The relation a successful walk produces.
    pub output: Output,
}

/// The relation a branch builds.
#[derive(Debug)]
pub(crate) struct Output {
    /// Which relation.
    pub kind: RelationKind,
    /// For each field in order, where its concept's words are.
    pub arguments: Vec<ConceptSlots>,
    /// How many slots the branch uses, its concepts' included, to size
    /// its captures.
    pub slots: u16,
}

/// Where an inlined concept left its words.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptSlots {
    /// The words that name the concept.
    pub words: Slot,
    /// The words that count it.
    pub quantity: Slot,
}

/// A walk over a linkage, as a regex over its moves. `N` is how it refers
/// to a saved word.
#[derive(Debug)]
pub(crate) enum Hir<R: LinkRelation, N = Slot> {
    /// Goes to the word where a trip starts.
    Origin(Origin<N>),
    /// Follows one link from the current word.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: End,
    },
    /// Saves the current word to a name.
    Save(N),
    /// Parts that all match, in order.
    Sequence(Vec<Self>),
    /// Alternatives, in priority order.
    Choice(Vec<Self>),
    /// Greedy repetition.
    Repeat {
        /// What repeats.
        item: Box<Self>,
        /// How many times.
        quantifier: Quantifier,
    },
}

impl<R: LinkRelation, N> Hir<R, N> {
    /// The parts in order, or the part itself when there is one.
    pub(crate) fn sequence(parts: Vec<Self>) -> Self {
        match <[Self; 1]>::try_from(parts) {
            Ok([part]) => part,
            Err(parts) => Self::Sequence(parts),
        }
    }

    /// The alternatives in order, or the one itself when there is one.
    pub(crate) fn choice(alternatives: Vec<Self>) -> Self {
        match <[Self; 1]>::try_from(alternatives) {
            Ok([alternative]) => alternative,
            Err(alternatives) => Self::Choice(alternatives),
        }
    }

    /// This, repeated as `quantifier` says.
    pub(crate) fn repeated(self, quantifier: Quantifier) -> Self {
        Self::Repeat {
            item: Box::new(self),
            quantifier,
        }
    }
}

impl<R: LinkRelation> Hir<R> {
    /// The same walk with every slot moved up by `base`, to inline a
    /// concept.
    ///
    /// `@head:words` with base 3 -> `@3:4`
    pub(crate) fn shifted(&self, base: u16) -> Self {
        match self {
            Self::Origin(Origin::Saved(slot)) => {
                Self::Origin(Origin::Saved(slot.shifted(base)))
            }
            Self::Origin(origin) => Self::Origin(*origin),
            Self::Step { link, end } => Self::Step {
                link: *link,
                end: *end,
            },
            Self::Save(slot) => Self::Save(slot.shifted(base)),
            Self::Sequence(parts) => Self::Sequence(
                parts.iter().map(|part| part.shifted(base)).collect(),
            ),
            Self::Choice(alternatives) => Self::Choice(
                alternatives
                    .iter()
                    .map(|alternative| alternative.shifted(base))
                    .collect(),
            ),
            Self::Repeat { item, quantifier } => {
                item.shifted(base).repeated(*quantifier)
            }
        }
    }
}

/// Where a trip starts.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin<N = Slot> {
    /// An end of the starting link. Only rules have one.
    Anchor {
        /// Which end.
        end: End,
        /// The byte of the `^`, for the error when a concept has one.
        at: usize,
    },
    /// The latest word saved to a name.
    Saved(N),
}

/// Which end of a link a step lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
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
                .expect("a branch saves fewer than 65536 names"),
        )
    }

    /// The position among the captures.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }

    /// The same slot moved up by `base`, for an inlined concept.
    pub(crate) fn shifted(self, base: u16) -> Self { Self(self.0 + base) }
}
