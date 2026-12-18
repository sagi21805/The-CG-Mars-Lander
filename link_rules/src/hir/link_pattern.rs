//! The link labels a step or an anchor looks for.

use link_grammar::{LinkLabel, LinkRelation, Subscript};

/// The most positions a link-grammar subscript has.
pub(crate) const SUBSCRIPT_POSITIONS: usize = 9;

/// `[PP! | I]`, one or more patterns in priority order.
#[derive(Debug, Clone)]
pub(crate) struct Links<R: LinkRelation>(pub Vec<LinkPattern<R>>);

impl<R: LinkRelation> Links<R> {
    /// Whether `label` matches one of the patterns.
    pub(crate) fn matches(&self, label: LinkLabel<R>) -> bool {
        self.0.iter().any(|pattern| pattern.matches(label))
    }
}

/// A link label that a rule looks for, such as `MVp` or `PP!`. Each link
/// of a file picks its matching, so a list such as `[PP! | I]` mixes
/// them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinkPattern<R: LinkRelation> {
    /// The link type, such as `MV`.
    relation: R,
    /// The subscript letters, such as `p`.
    subscript: Subscript,
    /// How a label's subscript has to compare with `subscript`.
    matching: Matching,
}

impl<R: LinkRelation> LinkPattern<R> {
    /// The pattern for `relation` with the letters of `subscript`.
    pub(crate) fn new(
        relation: R,
        subscript: &str,
        matching: Matching,
    ) -> Self {
        Self {
            relation,
            subscript: Subscript::new(subscript),
            matching,
        }
    }

    /// Whether `label` has the pattern's relation and a subscript the
    /// pattern's matching accepts.
    pub(crate) fn matches(self, label: LinkLabel<R>) -> bool {
        label.relation == self.relation
            && self.matching.accepts(self.subscript, label.subscript)
    }
}

/// How a pattern compares its subscript with a label's.
///
/// Both ways are stricter than link-grammar's connector matching, where a
/// missing letter matches anything, so the bare `E` of "never eats"
/// doesn't match `Em`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Matching {
    /// `MVp`. The label has every letter of the pattern, and may have
    /// more, so `MVp` matches `MVp` and `MVpn`, but not `MV` or `MVa`.
    AtLeast,
    /// `MVp!`. The label has the pattern's letters and no others, so
    /// `MVp!` matches only `MVp`.
    Exact,
}

impl Matching {
    /// Whether a label's `subscript` passes the pattern's `pattern`.
    fn accepts(self, pattern: Subscript, subscript: Subscript) -> bool {
        match self {
            // Every letter of `pattern`, each in the same position.
            Self::AtLeast => (0..SUBSCRIPT_POSITIONS).all(|position| {
                pattern.get(position).is_none_or(|letter| {
                    subscript.get(position) == Some(letter)
                })
            }),
            Self::Exact => pattern == subscript,
        }
    }
}
