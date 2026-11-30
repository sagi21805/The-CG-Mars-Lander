//! The checked form of a rules file, which the compiler reads, as
//! `regex-syntax`'s `Hir` is for a regex. Fragments are inlined, names
//! are slots and links are patterns.

mod check;
mod error;
mod translate;

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

pub(crate) use self::error::HirErrorKind;
pub(crate) use self::translate::Translator;
use crate::link_pattern::LinkPattern;
use crate::syntax::ast::End;

/// A saved name as a number, so the matcher never compares strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Slot(
    /// The name's index among one branch's or concept's names.
    pub u16,
);

impl Slot {
    /// A concept's parameter, the word its caller passes.
    pub(crate) const PARAMETER: Self = Self(0);
    /// The words that name a concept.
    pub(crate) const WORDS: Self = Self(1);
    /// The words that count a concept. Empty when it saves none.
    pub(crate) const QUANTITY: Self = Self(2);
    /// How many slots a concept has, from `PARAMETER` to `QUANTITY`.
    pub(crate) const CONCEPT_SLOTS: u16 = 3;

    /// The position among the captures.
    pub(crate) fn index(self) -> usize { usize::from(self.0) }

    /// The slot at `index`.
    fn new(index: usize) -> Self {
        Self(
            u16::try_from(index)
                .expect("a branch saves fewer than 65536 names"),
        )
    }
}

/// Which concept declaration a relation argument runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConceptIndex(
    /// The position in [`RuleSet::concepts`].
    pub u16,
);

/// A walk in the form the compiler reads.
#[derive(Debug)]
pub(crate) enum Hir<R: LinkRelation> {
    /// Jumps to where a trip starts.
    Origin(Origin),
    /// Follows one link from the current word.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: End,
    },
    /// Saves the current word to a name.
    Save(Slot),
    /// Parts that all match, in order.
    Sequence(Vec<Hir<R>>),
    /// Alternatives, in priority order.
    Choice(Vec<Hir<R>>),
    /// Greedy repetition.
    Repeat {
        /// What repeats.
        item: Box<Hir<R>>,
        /// The fewest repetitions that match.
        min: u32,
        /// The most repetitions, or `None` for no limit.
        max: Option<u32>,
    },
}

/// Where a trip starts, with its name resolved.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin {
    /// An end of the starting link. Only branches have one.
    Anchor(End),
    /// The latest word saved to a name.
    Saved(Slot),
}

/// A checked rules file, which the compiler reads.
#[derive(Debug)]
pub(crate) struct RuleSet<R: LinkRelation> {
    /// The rules in file order, which orders the output.
    pub rules: Vec<Rule<R>>,
    /// Each concept's walk from [`Slot::PARAMETER`], indexed by
    /// [`ConceptIndex`].
    pub concepts: Vec<Hir<R>>,
}

/// A rule with its links resolved.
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
    /// The walk, with fragments inlined.
    pub path: Hir<R>,
    /// The relation a successful walk produces.
    pub output: Output,
}

/// The relation a branch builds.
#[derive(Debug, Clone)]
pub(crate) struct Output {
    /// Which relation.
    pub kind: RelationKind,
    /// For each field in order, the concept to run and the saved word it
    /// starts from.
    pub arguments: Vec<(ConceptIndex, Slot)>,
    /// How many names the branch saves, to size its captures.
    pub slots: u16,
}
