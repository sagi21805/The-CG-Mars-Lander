//! Compiles the [`Hir`] into states. It compiles backwards, so each call
//! gets the state to continue at and returns the state to enter, and only
//! loops fill a state in afterwards.

use link_grammar::LinkRelation;

use super::{MatchId, Program, RuleEntry, State, StateId};
use crate::hir::{Hir, Output, Rule, RuleSet};

/// Builds the state and output tables while walking the HIR.
pub(super) struct Compiler<R: LinkRelation> {
    /// The states so far. A new state's [`StateId`] is its index.
    states: Vec<State<R>>,
    /// What each branch builds. A new branch's [`MatchId`] is its index.
    outputs: Vec<Output>,
}

impl<R: LinkRelation> Default for Compiler<R> {
    fn default() -> Self {
        Self {
            states: Vec::new(),
            outputs: Vec::new(),
        }
    }
}

impl<R: LinkRelation> Compiler<R> {
    /// The program of `rule_set`. Every concept ends at one shared
    /// `Accept`, and every branch at its own `Match`.
    pub(super) fn program(mut self, rule_set: RuleSet<R>) -> Program<R> {
        let accept = self.push(State::Accept);
        let concepts = rule_set
            .concepts
            .iter()
            .map(|concept| self.compile(concept, accept))
            .collect();
        let rules = rule_set
            .rules
            .into_iter()
            .map(|rule| self.rule(rule))
            .collect();
        Program {
            states: self.states,
            rules,
            outputs: self.outputs,
            concepts,
        }
    }

    /// The entry of `rule`, whose branches split in priority order.
    fn rule(&mut self, rule: Rule<R>) -> RuleEntry<R> {
        let slots = rule
            .branches
            .iter()
            .map(|branch| branch.output.slots)
            .max()
            .expect("a rule has a branch");
        let starts = rule
            .branches
            .into_iter()
            .map(|branch| {
                let id = MatchId(
                    u32::try_from(self.outputs.len())
                        .expect("a file has fewer than 2^32 branches"),
                );
                self.outputs.push(branch.output);
                let end = self.push(State::Match(id));
                self.compile(&branch.path, end)
            })
            .collect();
        RuleEntry {
            anchor: rule.anchor,
            start: self.choice(starts),
            slots,
        }
    }

    /// The entry state of `hir` followed by `next`.
    fn compile(&mut self, hir: &Hir<R>, next: StateId) -> StateId {
        match hir {
            Hir::Origin(origin) => self.push(State::Origin {
                origin: *origin,
                next,
            }),
            Hir::Step { link, end } => self.push(State::Step {
                link: *link,
                end: *end,
                next,
            }),
            Hir::Save(slot) => {
                self.push(State::Save { slot: *slot, next })
            }
            Hir::Sequence(parts) => parts
                .iter()
                .rev()
                .fold(next, |next, part| self.compile(part, next)),
            Hir::Choice(alternatives) => {
                let starts = alternatives
                    .iter()
                    .map(|alternative| self.compile(alternative, next))
                    .collect();
                self.choice(starts)
            }
            Hir::Repeat { item, min, max } => {
                self.repeat(item, *min, *max, next)
            }
        }
    }

    /// `min` required copies of `item`, then a loop or the optional
    /// copies up to `max`.
    ///
    /// `x{2,3} -> x x (x)?`, `x{1,} -> x x*`
    fn repeat(
        &mut self,
        item: &Hir<R>,
        min: u32,
        max: Option<u32>,
        next: StateId,
    ) -> StateId {
        let tail = match max {
            None => self.star(item, next),
            Some(max) => self.optional(item, max - min, next),
        };
        (0..min).fold(tail, |next, _| self.compile(item, next))
    }

    /// `x*`, a split that enters `x`, which returns to the split.
    /// Quantifiers are greedy, so the body comes first.
    ///
    /// ```text
    /// split ──1──► x ──► split
    ///   └────2───► next
    /// ```
    fn star(&mut self, item: &Hir<R>, next: StateId) -> StateId {
        let split = self.push(State::Split {
            alternatives: Vec::new(),
        });
        let body = self.compile(item, split);
        self.states[split.index()] = State::Split {
            alternatives: vec![body, next],
        };
        split
    }

    /// `count` optional copies, nested as `(x (x)?)?`. Every skip goes to
    /// `next`.
    fn optional(
        &mut self,
        item: &Hir<R>,
        count: u32,
        next: StateId,
    ) -> StateId {
        (0..count).fold(next, |inner, _| {
            let body = self.compile(item, inner);
            self.push(State::Split {
                alternatives: vec![body, next],
            })
        })
    }

    /// A split over `starts` in priority order, or the start itself when
    /// there is one.
    fn choice(&mut self, starts: Vec<StateId>) -> StateId {
        match <[StateId; 1]>::try_from(starts) {
            Ok([start]) => start,
            Err(alternatives) => self.push(State::Split { alternatives }),
        }
    }

    /// Adds `state` and returns its id.
    fn push(&mut self, state: State<R>) -> StateId {
        let id = StateId(
            u32::try_from(self.states.len())
                .expect("a rules file compiles to fewer than 2^32 states"),
        );
        self.states.push(state);
        id
    }
}
