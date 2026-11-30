//! Runs the automaton over a linkage. A depth-first backtracker tries
//! alternatives in priority order, so the first match it finds is the
//! highest-priority one, and each starting link gives at most one
//! relation.

mod walk;

use std::ops::ControlFlow;

use conceptual_graphs::{Concept, Context, FoundRelation};
use link_grammar::{Language, Link, LinkRelation, Linkage, Word};

use self::walk::{Captures, Ending, Position, Walk};
use crate::hir::{ConceptIndex, Slot};
use crate::link_pattern::{AnyPattern, LinkPattern};
use crate::nfa::{MatchId, Program, RuleEntry};
use crate::syntax::ast::End;

impl<R: LinkRelation> Program<R> {
    /// The relations the rules find in `linkage`, grouped by rule in file
    /// order, then in link order. A starting link gives the relation of
    /// the first branch that matches from it, if any.
    pub fn relations<'l, L: Language<Relation = R>>(
        &self,
        linkage: &'l Linkage<'l, L>,
    ) -> Vec<FoundRelation<'l, L>> {
        Matcher::new(self, linkage).relations()
    }
}

/// A program applied to one linkage.
struct Matcher<'p, 'l, L: Language> {
    /// The compiled rules.
    program: &'p Program<L::Relation>,
    /// The linkage's links, collected once because every step scans them.
    links: Vec<Link<'l, L>>,
    /// The words by position, because a `Word`'s index is private.
    words: Vec<Word<'l, L>>,
}

impl<'p, 'l, L: Language> Matcher<'p, 'l, L> {
    /// `program`, ready to run over `linkage`.
    fn new(
        program: &'p Program<L::Relation>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        Self {
            program,
            links: linkage.links().collect(),
            words: linkage.words().collect(),
        }
    }

    /// Every rule tried from every link its anchor accepts.
    fn relations(&self) -> Vec<FoundRelation<'l, L>> {
        self.program
            .rules
            .iter()
            .flat_map(|rule| {
                self.links
                    .iter()
                    .filter(|link| rule.anchor.matches_any(link.label()))
                    .filter_map(|link| self.rule_relation(rule, *link))
            })
            .collect()
    }

    /// The relation that `rule` builds when it starts from `link`.
    fn rule_relation(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: Link<'l, L>,
    ) -> Option<FoundRelation<'l, L>> {
        // Every branch begins with an origin, so the first word is a
        // placeholder.
        let start = Position::new(
            rule.start,
            link.left,
            Captures::new(rule.slots),
        );
        let ControlFlow::Break(Ending::Relation(relation)) =
            Walk::new(self, Some(link)).run(start)
        else {
            return None;
        };
        Some(relation)
    }

    /// The relation that the branch `id` builds from `captures`, or `None`
    /// when one of its concepts fails to match.
    fn relation(
        &self,
        id: MatchId,
        captures: &Captures,
    ) -> Option<FoundRelation<'l, L>> {
        let output = self.program.output(id);
        let concepts = output
            .arguments
            .iter()
            .map(|&(concept, slot)| {
                let start = captures
                    .last(slot)
                    .expect("translation checked that the word is saved");
                self.concept(concept, start)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(output.kind.join(concepts))
    }

    /// The first match of the concept at `index`, walking from the word
    /// `parameter`.
    fn concept(
        &self,
        index: ConceptIndex,
        parameter: usize,
    ) -> Option<Concept<'l, L>> {
        let mut captures = Captures::new(Slot::CONCEPT_SLOTS);
        captures.save(Slot::PARAMETER, parameter);
        let at = Position::new(
            self.program.concept_start(index),
            parameter,
            captures,
        );
        let ControlFlow::Break(Ending::Concept(captures)) =
            Walk::new(self, None).run(at)
        else {
            return None;
        };
        Some(Concept {
            words: self.words_in(&captures, Slot::WORDS),
            context: Context {
                quantity: self.words_in(&captures, Slot::QUANTITY),
                ..Context::default()
            },
        })
    }

    /// The words saved to `slot`, in sentence order.
    fn words_in(
        &self,
        captures: &Captures,
        slot: Slot,
    ) -> Vec<Word<'l, L>> {
        captures
            .words(slot)
            .map(|index| self.words[index])
            .collect()
    }

    /// The words that a link matching `pattern` reaches from `word`,
    /// landing on `end`, in linkage order. Landing on the right end means
    /// that `word` is the left end.
    fn reached(
        &self,
        word: usize,
        pattern: LinkPattern<L::Relation>,
        end: End,
    ) -> impl Iterator<Item = usize> {
        self.links.iter().filter_map(move |link| {
            let (from, to) = match end {
                End::Right => (link.left, link.right),
                End::Left => (link.right, link.left),
            };
            (from == word && pattern.matches(link.label())).then_some(to)
        })
    }
}
