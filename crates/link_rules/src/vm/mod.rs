//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and the walk never goes back, so each
//! starting link gives at most one relation. Each rule keeps the links its
//! matches crossed, and a rule doesn't start from a link that a rule it
//! gives way to kept.

mod linkage_graph;
mod walk;

use std::collections::BTreeSet;

use conceptual_graphs::{
    Concept, ConceptualGraph, Context, FoundRelation,
};
use link_grammar::{Language, Link, Linkage, Word};

use crate::compiler::RuleEntry;
use crate::hir::Step;
use crate::{LanguageRules, Program};
use linkage_graph::{LinkId, LinkageGraph, WordIndex};
use walk::{ConceptWords, Position, Walk};

/// A program applied to one linkage.
pub(crate) struct Matcher<'l, L: Language> {
    /// The compiled rules.
    program: &'static Program<L::Relation>,
    /// The linkage's words and links.
    graph: LinkageGraph<'l, L>,
}

impl<'l, L: LanguageRules> Matcher<'l, L> {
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
}

impl<'l, L: Language> Matcher<'l, L> {
    /// The first link `step` follows from `word`, by its patterns in list
    /// order, then in linkage order, and the word it reaches.
    fn first_reached(
        &self,
        word: WordIndex,
        step: &Step<L::Relation>,
    ) -> Option<(LinkId, WordIndex)> {
        step.links.0.iter().find_map(|pattern| {
            self.graph
                .links_beside(word, step.side)
                .find(|(_, link)| pattern.matches(link.label))
                .map(|(id, link)| {
                    (id, WordIndex::new(link.word(step.side)))
                })
        })
    }

    /// Adds to `target` the relation of every rule, from every link its
    /// anchor accepts and no rule it gives way to crossed, grouped by rule
    /// in file order, then in link order.
    pub(crate) fn add_relations_to(
        &self,
        target: &mut ConceptualGraph<'l, L>,
    ) {
        // The links each rule's matches crossed, by rule index. `unless`
        // names only rules declared above, and the rules run in file
        // order, so every lookup reads a rule that has finished.
        let mut claims: Vec<BTreeSet<LinkId>> =
            Vec::with_capacity(self.program.rules.len());
        for rule in &self.program.rules {
            let mut claim = BTreeSet::new();
            for (id, link) in self.starts(rule) {
                if rule
                    .unless
                    .iter()
                    .any(|above| claims[above.index()].contains(&id))
                {
                    continue;
                }
                // Only a match that adds its relation claims links, so a
                // skipped match claims nothing.
                if let Some((relation, crossed)) =
                    self.relation_from(rule, id, link)
                {
                    claim.extend(crossed);
                    target.add_relation(relation);
                }
            }
            claims.push(claim);
        }
    }

    /// The links `rule`'s anchor accepts, and their ids, in linkage order.
    fn starts(
        &self,
        rule: &RuleEntry<L::Relation>,
    ) -> impl Iterator<Item = (LinkId, &Link<L::Relation>)> {
        self.graph
            .links()
            .filter(|(_, link)| rule.anchor.matches(link.label))
    }

    /// The relation that `rule` builds when it starts from `link`, whose
    /// id is `start`, and the links its trips crossed, `start` first. Each
    /// trip runs from its side of the link, then each field's concept is
    /// called from its saved word, in field order.
    fn relation_from(
        &self,
        rule: &RuleEntry<L::Relation>,
        start: LinkId,
        link: &Link<L::Relation>,
    ) -> Option<(FoundRelation<'l, L>, Vec<LinkId>)> {
        let mut walk = Walk::new(self, rule.slots);
        for trip in &rule.trips {
            walk.run(Position {
                pc: trip.entry,
                word: WordIndex::new(link.word(trip.side)),
            })?;
        }
        // Taken before the concept calls, so their steps don't count.
        let mut crossed = vec![start];
        crossed.append(&mut walk.crossed);
        // One concept per field, in field order. The first call that stops
        // at a step gives `None`, so the rule gives no relation.
        let concepts = rule
            .output
            .arguments()
            .into_iter()
            .map(|&call| walk.call(call).map(|found| self.concept(&found)))
            .collect::<Option<Vec<_>>>()?;
        // The arity was checked when the rule was parsed.
        Some((rule.output.kind().join(concepts), crossed))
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
