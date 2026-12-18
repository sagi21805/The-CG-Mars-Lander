//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and the walk never goes back, so each
//! starting link gives at most one relation.

mod linkage_graph;
mod walk;

use std::collections::BTreeSet;

use conceptual_graphs::{
    Concept, ConceptualGraph, Context, FoundRelation,
};
use link_grammar::{Language, Link, Linkage, Word};

use crate::Program;
use crate::compiler::RuleEntry;
use crate::hir::Step;
use linkage_graph::{LinkageGraph, WordIndex};
use walk::{ConceptWords, Position, Walk};

/// A program applied to one linkage.
pub(crate) struct Matcher<'l, L: Language> {
    /// The compiled rules.
    program: &'static Program<L::Relation>,
    /// The linkage's words and links.
    graph: LinkageGraph<'l, L>,
}

impl<'l, L: Language> Matcher<'l, L> {
    /// `program`, ready to run over `linkage`.
    pub(crate) fn new(
        program: &'static Program<L::Relation>,
        linkage: &'l Linkage<'_, L>,
    ) -> Self {
        Self {
            program,
            graph: LinkageGraph::new(linkage),
        }
    }

    /// The first word `step` reaches from `word`, by its patterns in list
    /// order, then in linkage order.
    fn first_reached(
        &self,
        word: WordIndex,
        step: &Step<L::Relation>,
    ) -> Option<WordIndex> {
        step.links.0.iter().find_map(|pattern| {
            self.graph
                .links_beside(word, step.side)
                .find(|link| pattern.matches(link.label))
                .map(|link| WordIndex::new(link.word(step.side)))
        })
    }

    /// Adds to `target` the relation of every rule, from every link its
    /// anchor accepts, grouped by rule in file order, then in link order.
    pub(crate) fn add_relations_to(
        &self,
        target: &mut ConceptualGraph<'l, L>,
    ) {
        for rule in &self.program.rules {
            let starts = self
                .graph
                .links
                .iter()
                .filter(|link| rule.anchor.matches(link.label));
            for link in starts {
                if let Some(relation) = self.relation_from(rule, link) {
                    target.add_relation(relation);
                }
            }
        }
    }

    /// The relation that `rule` builds when it starts from `link`. Each
    /// trip runs from its side of the link, then each field's concept is
    /// called from its saved word, in field order.
    fn relation_from(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: &Link<L::Relation>,
    ) -> Option<FoundRelation<'l, L>> {
        let mut walk = Walk::new(self, rule.slots);
        for trip in &rule.trips {
            walk.run(Position {
                pc: trip.entry,
                word: WordIndex::new(link.word(trip.side)),
            })?;
        }
        // One concept per field, in field order. The first call that stops
        // at a step gives `None`, so the rule gives no relation.
        let concepts = rule
            .output
            .arguments()
            .into_iter()
            .map(|&call| walk.call(call).map(|found| self.concept(&found)))
            .collect::<Option<Vec<_>>>()?;
        // The arity was checked when the rule was parsed.
        Some(rule.output.kind().join(concepts))
    }

    /// The concept whose words a call collected.
    fn concept(&self, found: &ConceptWords) -> Concept<'l, L> {
        Concept {
            words: self.words(&found.words),
            context: Context {
                quantity: self.words(&found.quantity),
                ..Context::default()
            },
        }
    }

    /// The words at `indices`, in sentence order.
    fn words(&self, indices: &BTreeSet<WordIndex>) -> Vec<Word<'l, L>> {
        indices
            .iter()
            .map(|&index| self.graph.word(index).word)
            .collect()
    }
}
