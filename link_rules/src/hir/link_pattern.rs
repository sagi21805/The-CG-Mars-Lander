//! The link labels a step or an anchor looks for.

use std::marker::PhantomData;

use link_grammar::english::Relation;
use link_grammar::{LinkLabel, LinkRelation, Subscript};

/// The most positions a link-grammar subscript has.
pub(crate) const SUBSCRIPT_POSITIONS: usize = 9;

/// A link label that a rule looks for, such as `MVp` or `PP!`. Each link
/// of a file picks its matching, and a list such as `[PP! | I]` mixes
/// them, so [`Links`] holds this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LinkPattern<R: LinkRelation = Relation> {
    /// `MVp`, which matches `MVp` and `MVpn`.
    AtLeast(TypedLinkPattern<AtLeast, R>),
    /// `MVp!`, which matches only `MVp`.
    Exact(TypedLinkPattern<Exact, R>),
}

impl<R: LinkRelation> LinkPattern<R> {
    /// Whether `label` has the pattern's relation and a subscript the
    /// pattern accepts.
    pub(crate) fn matches(self, label: LinkLabel<R>) -> bool {
        match self {
            Self::AtLeast(pattern) => pattern.matches(label),
            Self::Exact(pattern) => pattern.matches(label),
        }
    }
}

/// `[PP! | I]`, one or more patterns in priority order.
#[derive(Debug, Clone)]
pub(crate) struct Links<R: LinkRelation>(pub Vec<LinkPattern<R>>);

impl<R: LinkRelation> Links<R> {
    /// Whether `label` matches one of the patterns.
    pub(crate) fn matches(&self, label: LinkLabel<R>) -> bool {
        self.0.iter().any(|pattern| pattern.matches(label))
    }
}

/// A link label that a rule looks for, whose matching `M` is known when
/// the code is compiled. `NIn` is
/// `TypedLinkPattern::<AtLeast>::new(Relation::NI, "n")`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TypedLinkPattern<M: Matching, R: LinkRelation = Relation>
{
    relation: R,
    subscript: Subscript,
    matching: PhantomData<M>,
}

impl<M: Matching, R: LinkRelation> TypedLinkPattern<M, R> {
    /// The pattern for `relation` with the letters of `subscript`.
    pub(crate) const fn new(relation: R, subscript: &str) -> Self {
        Self {
            relation,
            subscript: Subscript::new(subscript),
            matching: PhantomData,
        }
    }

    /// Whether `label` has the pattern's relation and a subscript that
    /// `M` accepts.
    pub(crate) fn matches(self, label: LinkLabel<R>) -> bool {
        label.relation == self.relation
            && M::accepts(self.subscript, label.subscript)
    }
}

/// How a pattern compares its subscript with a label's.
///
/// Both ways are stricter than link-grammar's connector matching, where a
/// missing letter matches anything, so the bare `E` of "never eats"
/// doesn't match `Em`.
pub(crate) trait Matching: Copy {
    /// Whether a label's `subscript` passes the pattern's `pattern`.
    fn accepts(pattern: Subscript, subscript: Subscript) -> bool;
}

/// The label has every letter of the pattern, and may have more. `MVp`
/// matches `MVp` and `MVpn`, but not `MV` or `MVa`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AtLeast;

impl Matching for AtLeast {
    /// Whether `subscript` has every letter of `pattern`, each in the same
    /// position.
    fn accepts(pattern: Subscript, subscript: Subscript) -> bool {
        (0..SUBSCRIPT_POSITIONS).all(|position| {
            pattern.get(position).is_none_or(|letter| {
                subscript.get(position) == Some(letter)
            })
        })
    }
}

/// The label has the pattern's letters and no others. `MVp!` matches only
/// `MVp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Exact;

impl Matching for Exact {
    fn accepts(pattern: Subscript, subscript: Subscript) -> bool {
        pattern == subscript
    }
}
