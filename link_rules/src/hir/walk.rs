//! A walk and the parts it is made of, from trips down to steps.

use link_grammar::LinkRelation;

use super::Links;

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
    /// Takes a step again and again.
    Repeat(Repeat<R, N>),
}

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

/// One step, taken while a link matches, or at most once for `?`.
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

/// Which side of a link a step lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkSide {
    /// `.L`, the link's left word.
    Left,
    /// `.R`, the link's right word.
    Right,
}

/// How many times a step repeats.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Quantifier {
    /// `?`, at most once.
    Optional,
    /// `*`, any number of times.
    Star,
}
