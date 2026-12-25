//! The database, whose `insert` and `query` share one search for a graph's
//! place in the hierarchy.

use std::collections::BTreeSet;

use conceptual_graphs::{Concept, ConceptualGraph, ConceptualRelation};
use link_grammar::Language;

use crate::generality::Generalizes;
use crate::hierarchy::{Hierarchy, Node};
use crate::normalized::NormalizedGraph;
use crate::store::{
    ConceptKey, GraphKey, Graphs, Key, RelationKey, Store,
};

/// Conceptual graphs, each stored once and linked to the graphs right
/// above it, which are more general, and right below it, which are more
/// specific. [`GraphKey::EPSILON`], the empty graph, is above them all.
///
/// A graph generalizes another when each of its relations generalizes one
/// of the other's (`theory.pdf`, §5.3). Each relation is matched alone, so
/// two relations that share a concept may match two that don't.
#[derive(Debug)]
pub struct AssociativeDatabase {
    concepts: Store<ConceptKey, Concept<String>>,
    relations: Store<RelationKey, ConceptualRelation<ConceptKey>>,
    /// The graphs that have each relation, by the relation's key.
    graphs_with: Vec<Vec<GraphKey>>,
    graphs: Graphs,
    /// Where each graph was read, by the graph's key.
    sources: Vec<Vec<Source>>,
    hierarchy: Hierarchy,
}

/// Where a graph was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// The document's name, such as `cat.txt`.
    pub document: String,
    /// The line of the document that holds the sentence.
    pub line: usize,
}

impl AssociativeDatabase {
    /// A database with only [`GraphKey::EPSILON`].
    pub fn new() -> Self {
        Self {
            concepts: Store::new(),
            relations: Store::new(),
            graphs_with: Vec::new(),
            graphs: Graphs::new(),
            sources: vec![Vec::new()],
            hierarchy: Hierarchy::new(),
        }
    }

    /// Stores `graph` and returns its key. When a stored graph already
    /// says the same, that one is kept and also gets `source`. A graph
    /// with no relations is [`GraphKey::EPSILON`].
    pub fn insert<L: Language>(
        &mut self,
        graph: &ConceptualGraph<'_, L>,
        source: Option<Source>,
    ) -> GraphKey {
        let graph = NormalizedGraph::from(graph);
        let key = match self.place(&graph) {
            Place::Known(key) => key,
            Place::Between(node) => self.add(graph, node),
        };
        self.sources[key.position()].extend(source);
        key
    }

    /// The graphs that say all that `graph` says, or more, in the order
    /// they were stored. The database doesn't keep `graph`. Every stored
    /// graph answers one with no relations.
    ///
    /// `Svo(dogs, chase, something)` -> `Svo(dogs, chase, cats)`
    pub fn query<L: Language>(
        &self,
        graph: &ConceptualGraph<'_, L>,
    ) -> Vec<GraphKey> {
        let nearest = match self.place(&NormalizedGraph::from(graph)) {
            Place::Known(key) => vec![key],
            Place::Between(node) => node.more_specific,
        };
        self.hierarchy.with_all_below(nearest).into_iter().collect()
    }

    /// The relations of the graph at `key`, with their concepts.
    pub fn relations(
        &self,
        key: GraphKey,
    ) -> impl Iterator<Item = ConceptualRelation<&Concept<String>>> {
        self.graphs[key]
            .iter()
            .map(|&relation| self.with_concepts(self.relations[relation]))
    }

    /// Where the graph at `key` was read, once per known source.
    pub fn sources(&self, key: GraphKey) -> &[Source] {
        &self.sources[key.position()]
    }

    /// The graphs right above the one at `key`, which say less.
    pub fn more_general(&self, key: GraphKey) -> &[GraphKey] {
        &self.hierarchy[key].more_general
    }

    /// The graphs right below the one at `key`, which say more.
    pub fn more_specific(&self, key: GraphKey) -> &[GraphKey] {
        &self.hierarchy[key].more_specific
    }

    /// Finds where `graph` belongs.
    fn place(&self, graph: &NormalizedGraph) -> Place {
        let comparison = self.compare(graph);
        let more_general = self.hierarchy.lowest(|stored| {
            comparison.is_generalized_by(&self.graphs[stored])
        });
        match more_general[..] {
            // A graph that says the same is the only one the walk ends at,
            // as the walk goes through every graph above it.
            [same] if comparison.generalizes(&self.graphs[same]) => {
                Place::Known(same)
            }
            _ => Place::Between(Node {
                more_general,
                more_specific: self
                    .hierarchy
                    .highest(&self.graphs_below(&comparison)),
            }),
        }
    }

    /// Compares every stored relation to those of `graph`, both ways.
    fn compare(&self, graph: &NormalizedGraph) -> Comparison {
        let mut comparison = Comparison::default();
        for relation in &graph.0 {
            let relation = relation.as_ref();
            let mut more_specific = BTreeSet::new();
            for (key, &stored) in self.relations.iter() {
                let stored = self.with_concepts(stored);
                if stored.generalizes(&relation) {
                    comparison.more_general.insert(key);
                }
                if relation.generalizes(&stored) {
                    more_specific.insert(key);
                }
            }
            comparison.more_specific.push(more_specific);
        }
        comparison
    }

    /// `relation` with its concepts instead of their keys.
    fn with_concepts(
        &self,
        relation: ConceptualRelation<ConceptKey>,
    ) -> ConceptualRelation<&Concept<String>> {
        relation.map(|concept| &self.concepts[concept])
    }

    /// The stored graphs that the compared graph, which has at least one
    /// relation, generalizes. They are the graphs that have, for each of
    /// its relations, one that it generalizes.
    fn graphs_below(&self, comparison: &Comparison) -> BTreeSet<GraphKey> {
        comparison
            .more_specific
            .iter()
            .map(|relations| {
                relations
                    .iter()
                    .flat_map(|key| &self.graphs_with[key.position()])
                    .copied()
                    .collect::<BTreeSet<_>>()
            })
            .reduce(|common, graphs| &common & &graphs)
            .unwrap_or_default()
    }

    /// Stores `graph` between its neighbours in `node`.
    fn add(&mut self, graph: NormalizedGraph, node: Node) -> GraphKey {
        let relations = graph
            .0
            .into_iter()
            .map(|relation| self.add_relation(relation))
            .collect::<BTreeSet<_>>();
        let key = self.graphs.push(&relations);
        for relation in relations {
            self.graphs_with[relation.position()].push(key);
        }
        self.sources.push(Vec::new());
        self.hierarchy.insert(key, node);
        key
    }

    /// Stores `relation` and its concepts, each unless it is there
    /// already.
    fn add_relation(
        &mut self,
        relation: ConceptualRelation<Concept<String>>,
    ) -> RelationKey {
        let relation = relation.map(|concept| self.concepts.add(concept));
        let key = self.relations.add(relation);
        // A new relation starts with no graphs.
        self.graphs_with.resize_with(self.relations.len(), Vec::new);
        key
    }
}

impl Default for AssociativeDatabase {
    fn default() -> Self { Self::new() }
}

/// Where a graph belongs in the hierarchy.
enum Place {
    /// At a stored graph that says the same.
    Known(GraphKey),
    /// Between these neighbours.
    Between(Node),
}

/// How the stored relations compare to those of one graph. Stored graphs
/// share relations, so this compares each relation once, and comparing a
/// graph only looks up keys (`theory.pdf`, §4.5).
#[derive(Default)]
struct Comparison {
    /// The stored relations that generalize one of the graph's.
    more_general: BTreeSet<RelationKey>,
    /// For each of the graph's relations, the stored ones it generalizes.
    more_specific: Vec<BTreeSet<RelationKey>>,
}

impl Comparison {
    /// Whether the stored graph with `relations` generalizes the graph.
    fn is_generalized_by(&self, relations: &[RelationKey]) -> bool {
        relations
            .iter()
            .all(|relation| self.more_general.contains(relation))
    }

    /// Whether the graph generalizes the stored graph with `relations`.
    fn generalizes(&self, relations: &[RelationKey]) -> bool {
        self.more_specific.iter().all(|more_specific| {
            relations
                .iter()
                .any(|relation| more_specific.contains(relation))
        })
    }
}
