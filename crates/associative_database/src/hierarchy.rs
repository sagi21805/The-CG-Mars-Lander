//! The partial order of the stored graphs. It holds only their keys, and
//! its caller compares the graphs.

use std::collections::BTreeSet;
use std::ops::{Index, IndexMut};

use crate::store::{GraphKey, Key};

/// The stored graphs, ordered from [`GraphKey::EPSILON`] at the top down
/// to the most specific ones (`theory.pdf`, §5.2). A graph can be below
/// several others.
#[derive(Debug)]
pub(crate) struct Hierarchy {
    /// Each graph's neighbours, by the graph's key.
    nodes: Vec<Node>,
}

/// A graph's nearest neighbours. Each link is held by both of its ends, as
/// `more_specific` of the graph above and `more_general` of the one below.
#[derive(Debug, Default)]
pub(crate) struct Node {
    /// The graphs right above.
    pub(crate) more_general: Vec<GraphKey>,
    /// The graphs right below.
    pub(crate) more_specific: Vec<GraphKey>,
}

impl Hierarchy {
    /// Only [`GraphKey::EPSILON`].
    pub(crate) fn new() -> Self {
        Self {
            nodes: vec![Node::default()],
        }
    }

    /// Adds the next graph, `key`, between its neighbours in `node`.
    ///
    /// `A -> C` with `B` between them -> `A -> B -> C`
    pub(crate) fn insert(&mut self, key: GraphKey, node: Node) {
        // A link from a graph above to one below now passes through `key`.
        for &general in &node.more_general {
            let below = &mut self[general].more_specific;
            below.retain(|graph| !node.more_specific.contains(graph));
            below.push(key);
        }
        for &specific in &node.more_specific {
            let above = &mut self[specific].more_general;
            above.retain(|graph| !node.more_general.contains(graph));
            above.push(key);
        }
        self.nodes.push(node);
    }

    /// Walks down from epsilon, into every child that `is_general`
    /// accepts, and gives the graphs where it accepts no child, in key
    /// order.
    ///
    /// When `is_general` accepts a graph, it must accept every graph above
    /// it.
    pub(crate) fn lowest(
        &self,
        is_general: impl Fn(GraphKey) -> bool,
    ) -> Vec<GraphKey> {
        let mut lowest = Vec::new();
        // A graph can be reached from each of its parents.
        let mut seen = BTreeSet::new();
        let mut pending = vec![GraphKey::EPSILON];
        while let Some(graph) = pending.pop() {
            let below = self[graph]
                .more_specific
                .iter()
                .copied()
                .filter(|&child| is_general(child))
                .collect::<Vec<_>>();
            if below.is_empty() {
                lowest.push(graph);
            }
            pending.extend(
                below.into_iter().filter(|&child| seen.insert(child)),
            );
        }
        lowest.sort_unstable();
        lowest
    }

    /// The graphs of `graphs` that have no parent among them, in key
    /// order.
    ///
    /// `graphs` must hold every graph that is between two of its graphs.
    pub(crate) fn highest(
        &self,
        graphs: &BTreeSet<GraphKey>,
    ) -> Vec<GraphKey> {
        graphs
            .iter()
            .copied()
            .filter(|&graph| {
                self[graph]
                    .more_general
                    .iter()
                    .all(|parent| !graphs.contains(parent))
            })
            .collect()
    }

    /// `graphs` and every graph below them.
    pub(crate) fn with_all_below(
        &self,
        graphs: Vec<GraphKey>,
    ) -> BTreeSet<GraphKey> {
        let mut found = BTreeSet::new();
        let mut pending = graphs;
        while let Some(graph) = pending.pop() {
            if found.insert(graph) {
                pending.extend(&self[graph].more_specific);
            }
        }
        found
    }
}

impl Index<GraphKey> for Hierarchy {
    type Output = Node;

    fn index(&self, key: GraphKey) -> &Node { &self.nodes[key.position()] }
}

impl IndexMut<GraphKey> for Hierarchy {
    fn index_mut(&mut self, key: GraphKey) -> &mut Node {
        &mut self.nodes[key.position()]
    }
}
