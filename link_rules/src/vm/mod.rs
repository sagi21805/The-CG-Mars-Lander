//! Runs the program over a linkage. Every step follows the first link
//! that matches, in priority order, and the walk never goes back, so each
//! starting link gives at most one relation.

mod captures;
mod linkage_graph;
mod walk;

use conceptual_graphs::{Concept, Context, FoundRelation};
use link_grammar::{Language, Linkage, Word};

use crate::Program;
use crate::compiler::RuleEntry;
use crate::hir::{CallId, Capture, ConceptOutput, LinkSide, Step};
use captures::Captures;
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
        let captures = Walk::new(self, rule, link).run(start)?;
        Some(rule.output.map(|call| self.concept(call, &captures)))
    }

    /// The concept that `call` captured.
    fn concept(
        &self,
        call: CallId,
        captures: &Captures,
    ) -> Concept<'l, L> {
        let output = |output| Capture { call, output };
        Concept {
            words: self.words_in(captures, output(ConceptOutput::Words)),
            context: Context {
                quantity: self
                    .words_in(captures, output(ConceptOutput::Quantity)),
                ..Context::default()
            },
        }
    }

    /// The words added to `capture`, in sentence order.
    fn words_in(
        &self,
        captures: &Captures,
        capture: Capture,
    ) -> Vec<Word<'l, L>> {
        captures
            .words(capture)
            .into_iter()
            .map(|index| self.graph.word(index).word)
            .collect()
    }
}
