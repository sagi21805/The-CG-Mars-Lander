//! The backtracker, and the words it saves along one path.

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use conceptual_graphs::FoundRelation;
use link_grammar::{Language, Link};

use super::Matcher;
use crate::hir::{Origin, Slot};
use crate::link_pattern::LinkPattern;
use crate::nfa::{State, StateId};
use crate::syntax::ast::End;

/// One walk from one starting link or concept word.
pub(super) struct Walk<'m, 'p, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'p, 'l, L>,
    /// The starting link, for `^.L` and `^.R`. A concept's walk has none,
    /// and translation checks that it never uses `^`.
    anchor: Option<Link<'l, L>>,
    /// The splits on the current path, for the cycle guard.
    splits: Vec<Position>,
}

/// Where a walk stopped. A branch's walk only reaches `Match` and a
/// concept's only `Accept`, so each caller expects one variant.
pub(super) enum Ending<'l, L: Language> {
    /// A branch matched, and so did the concepts of its relation.
    Relation(FoundRelation<'l, L>),
    /// A concept matched, with its words in the fixed slots.
    Concept(Captures),
}

impl<'m, 'p, 'l, L: Language> Walk<'m, 'p, 'l, L> {
    /// A walk over `matcher`'s linkage from `anchor`.
    pub(super) fn new(
        matcher: &'m Matcher<'p, 'l, L>,
        anchor: Option<Link<'l, L>>,
    ) -> Self {
        Self {
            matcher,
            anchor,
            splits: Vec::new(),
        }
    }

    /// Breaks with the first ending reached from `at`, or continues when
    /// no path from it ends.
    pub(super) fn run(
        &mut self,
        at: Position,
    ) -> ControlFlow<Ending<'l, L>> {
        let matcher = self.matcher;
        match matcher.program.state(at.state) {
            State::Origin { origin, next } => {
                let word = self.origin_word(*origin, &at.captures);
                self.run(at.moved(*next, word))
            }
            State::Save { slot, next } => self.run(at.saved(*slot, *next)),
            State::Step { link, end, next } => {
                self.step(&at, *link, *end, *next)
            }
            State::Split { alternatives } => self.split(at, alternatives),
            // A relation whose concept fails backtracks, as a failed
            // lookahead does, so a later path may still match.
            State::Match(id) => {
                match matcher.relation(*id, &at.captures) {
                    Some(relation) => {
                        ControlFlow::Break(Ending::Relation(relation))
                    }
                    None => ControlFlow::Continue(()),
                }
            }
            State::Accept => {
                ControlFlow::Break(Ending::Concept(at.captures))
            }
        }
    }

    /// Follows each link from `at` that matches `pattern`, in linkage
    /// order.
    fn step(
        &mut self,
        at: &Position,
        pattern: LinkPattern<L::Relation>,
        end: End,
        next: StateId,
    ) -> ControlFlow<Ending<'l, L>> {
        let matcher = self.matcher;
        matcher
            .reached(at.word, pattern, end)
            .try_for_each(|word| self.run(at.clone().moved(next, word)))
    }

    /// Tries each alternative in order. A path that returns to a split
    /// with nothing changed stops there, which ends every loop, because
    /// a sentence has finitely many words to save.
    fn split(
        &mut self,
        at: Position,
        alternatives: &[StateId],
    ) -> ControlFlow<Ending<'l, L>> {
        if self.splits.contains(&at) {
            return ControlFlow::Continue(());
        }
        self.splits.push(at.clone());
        let flow = alternatives.iter().try_for_each(|&next| {
            self.run(at.clone().moved(next, at.word))
        });
        self.splits.pop();
        flow
    }

    /// The word `origin` jumps to.
    fn origin_word(&self, origin: Origin, captures: &Captures) -> usize {
        match origin {
            Origin::Anchor(end) => {
                let link = self
                    .anchor
                    .expect("translation keeps `^` out of concepts");
                match end {
                    End::Left => link.left,
                    End::Right => link.right,
                }
            }
            Origin::Saved(slot) => captures
                .last(slot)
                .expect("translation checked that the name is saved"),
        }
    }
}

/// Where one path of the walk stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Position {
    /// The next state to run.
    state: StateId,
    /// The current word's index in the linkage.
    word: usize,
    /// What this path has saved.
    captures: Captures,
}

impl Position {
    /// At `state` on the word `word`, having saved `captures`.
    pub(super) fn new(
        state: StateId,
        word: usize,
        captures: Captures,
    ) -> Self {
        Self {
            state,
            word,
            captures,
        }
    }

    /// The same path, next at `state` on `word`.
    fn moved(self, state: StateId, word: usize) -> Self {
        Self {
            state,
            word,
            ..self
        }
    }

    /// The same path with the current word saved to `slot`, next at
    /// `state`.
    fn saved(mut self, slot: Slot, state: StateId) -> Self {
        self.captures.save(slot, self.word);
        self.state = state;
        self
    }
}

/// Every name of one branch or concept along one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Captures(
    /// One capture per name, indexed by [`Slot`].
    Vec<Capture>,
);

impl Captures {
    /// `slots` names with nothing saved.
    pub(super) fn new(slots: u16) -> Self {
        Self(vec![Capture::default(); usize::from(slots)])
    }

    /// Saves `word` to `slot`.
    pub(super) fn save(&mut self, slot: Slot, word: usize) {
        let capture = &mut self.0[slot.index()];
        capture.words.insert(word);
        capture.last = Some(word);
    }

    /// The latest word saved to `slot`, for `@name` and `concept(name)`.
    pub(super) fn last(&self, slot: Slot) -> Option<usize> {
        self.0[slot.index()].last
    }

    /// Every word saved to `slot`, once each, in sentence order.
    pub(super) fn words(&self, slot: Slot) -> impl Iterator<Item = usize> {
        self.0[slot.index()].words.iter().copied()
    }
}

/// What one name holds. A set, not a list, because a sentence has
/// finitely many words, which bounds the captures and lets the cycle guard
/// end every walk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Capture {
    /// Every word saved to the name, in sentence order.
    words: BTreeSet<usize>,
    /// The latest word saved.
    last: Option<usize>,
}
