//! A walk and the parts it is made of, from trips down to steps.

use link_grammar::LinkRelation;

use super::Links;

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
