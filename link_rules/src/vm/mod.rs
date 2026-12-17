//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and the walk never goes back, so each
//! starting link gives at most one relation.

mod concept_words;
mod linkage_graph;
mod walk;

use std::collections::BTreeSet;

use conceptual_graphs::{Concept, Context, FoundRelation};
use link_grammar::{Language, Linkage, Word};

use crate::Program;
use crate::compiler::RuleEntry;
use crate::hir::{LinkSide, Step};
use concept_words::ConceptWords;
use linkage_graph::{LinkNode, LinkageGraph, WordIndex};
use walk::{Position, Walk};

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
        linkage: &'l Linkage<'l, L>,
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
                .map(|link| link.word(step.side))
        })
    }

    /// Every rule tried from every link its anchor accepts.
    pub(crate) fn relations(&self) -> Vec<FoundRelation<'l, L>> {
        self.program
            .rules
            .iter()
            .flat_map(|rule| {
                self.graph
                    .links
                    .iter()
                    .filter(|link| rule.anchor.matches(link.label))
                    .filter_map(|link| self.rule_relation(rule, link))
            })
            .collect()
    }

    /// The relation that `rule` builds when it starts from `link`.
    fn rule_relation(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: &LinkNode<L::Relation>,
    ) -> Option<FoundRelation<'l, L>> {
        // A rule's walk is trips, and every trip begins at an origin, so
        // the first word is a placeholder.
        let start = Position {
            pc: rule.start,
            word: link.word(LinkSide::Left),
        };
        let mut walk = Walk::new(self, rule, link);
        walk.run(start)?;
        let found =
            rule.calls.try_map(|call| walk.call(call).ok_or(())).ok()?;
        Some(found.map(|words| self.concept(&words)))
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
