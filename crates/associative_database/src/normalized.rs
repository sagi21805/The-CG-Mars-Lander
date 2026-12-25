//! The one form in which the database compares graphs (`theory.pdf`, §5.3,
//! step 1).

use std::collections::BTreeSet;

use conceptual_graphs::{Concept, ConceptualGraph, ConceptualRelation};
use link_grammar::Language;

/// A graph with its words as text, and its relations sorted, each once.
/// The relations are in the order [`ConceptualRelation`] declares them,
/// then in the order of their concepts' text, field by field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NormalizedGraph(
    pub(crate) BTreeSet<ConceptualRelation<Concept<String>>>,
);

/// Drops where each word stood, so relations that read the same become
/// one.
///
/// `Svo(dogs.n, chase.v, cats.n)`, `Agent(dogs.n, run.v)` ->
/// `Agent(dogs, run)`, `Svo(dogs, chase, cats)`
impl<L: Language> From<&ConceptualGraph<'_, L>> for NormalizedGraph {
    fn from(graph: &ConceptualGraph<'_, L>) -> Self {
        Self(
            graph
                .relations
                .iter()
                .map(|relation| relation.map(|id| graph[id].to_text()))
                .collect(),
        )
    }
}
