//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and a walk never goes back. When that
//! link leads to a list, one walk goes on from each member, so a starting
//! link gives a relation for each choice of members. Each rule keeps the
//! links its matches crossed, and a rule doesn't start from a link that a
//! rule it gives way to kept.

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
    /// order, then in linkage order, and the word it reaches. A link to a
    /// list gives one of these for each member, in sentence order.
    fn reached(
        &self,
        word: WordIndex,
        step: &Step<L::Relation>,
    ) -> Vec<(LinkId, WordIndex)> {
        let beside = || self.graph.links_beside(word, step.side);
        let first = step.links.0.iter().find_map(|pattern| {
            beside().find(|(_, link)| pattern.matches(link.label))
        });
        let Some((first, _)) = first else {
            return Vec::new();
        };
        beside()
            .filter(|&(id, _)| self.graph.is_one_link(id, first))
            .map(|(id, link)| (id, WordIndex::new(link.word(step.side))))
            .collect()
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
                for (relation, crossed) in
                    self.relations_from(rule, id, link)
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

    /// The relations that `rule` builds when it starts from `link`, whose
    /// id is `start`, each with the links its trips crossed, `start`
    /// first. Each trip runs from its side of the link, then each field's
    /// concept is called from its saved word, in field order.
    fn relations_from(
        &self,
        rule: &RuleEntry<L::Relation>,
        start: LinkId,
        link: &Link<L::Relation>,
    ) -> Vec<(FoundRelation<'l, L>, Vec<LinkId>)> {
        let mut walks = vec![Walk::new(self, start, rule.slots)];
        for trip in &rule.trips {
            let at = Position {
                pc: trip.entry,
                word: WordIndex::new(link.word(trip.side)),
            };
            walks =
                walks.into_iter().flat_map(|walk| walk.run(at)).collect();
        }
        walks
            .into_iter()
            .flat_map(|walk| {
                // Taken before the concept calls, so their steps don't
                // count.
                let crossed = walk.crossed.clone();
                self.relations_of(rule, walk)
                    .into_iter()
                    .map(move |relation| (relation, crossed.clone()))
            })
            .collect()
    }

    /// The relations of `walk`, which has run `rule`'s trips. There are
    /// several when a concept crosses a list, as in "cats can eat and
    /// sleep".
    fn relations_of(
        &self,
        rule: &RuleEntry<L::Relation>,
        walk: Walk<'_, 'l, L>,
    ) -> Vec<FoundRelation<'l, L>> {
        let mut walks = vec![walk];
        for &call in rule.output.arguments() {
            walks = walks
                .into_iter()
                .flat_map(|walk| walk.call(call))
                .collect();
        }
        // The arity was checked when the rule was parsed.
        walks
            .into_iter()
            .map(|walk| {
                let concepts =
                    walk.concepts.iter().map(|found| self.concept(found));
                rule.output.kind().join(concepts)
            })
            .collect()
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
