//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and the walk never goes back, so each
//! starting link gives at most one relation. A rule doesn't start from a
//! link that a rule it gives way to crosses, which is found by running
//! that rule again, so nothing is kept between starting links.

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
use linkage_graph::{LinkId, LinkageGraph, WordIndex};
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
    /// anchor accepts and no rule it gives way to crosses, grouped by rule
    /// in file order, then in link order.
    pub(crate) fn add_relations_to(
        &self,
        target: &mut ConceptualGraph<'l, L>,
    ) {
        for rule in &self.program.rules {
            for (id, link) in self.starts(rule) {
                if self.claimed(rule, id) {
                    continue;
                }
                if let Some((relation, _)) =
                    self.relation_from(rule, id, link)
                {
                    target.add_relation(relation);
                }
            }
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

    /// Whether a rule that `rule` gives way to matches from one of its
    /// starts and crosses `link`. Each call runs those rules again. Their
    /// own `unless` isn't checked.
    fn claimed(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: LinkId,
    ) -> bool {
        rule.unless.iter().any(|&above| {
            let above = &self.program.rules[above.index()];
            self.starts(above).any(|(id, start)| {
                self.relation_from(above, id, start)
                    .is_some_and(|(_, crossed)| crossed.contains(&link))
            })
        })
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
