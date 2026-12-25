//! The lists that hold each concept, relation and graph once, and the keys
//! that refer to them. A key is a position in its list, so nothing here
//! holds a reference.

use std::collections::BTreeSet;
use std::ops::Index;

/// A position in one of the database's lists.
pub(crate) trait Key: Copy {
    /// The key of the value at `position`.
    fn new(position: usize) -> Self;
    /// The position in the list.
    fn position(self) -> usize;
}

/// A stored concept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct ConceptKey(usize);

/// A stored relation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RelationKey(usize);

/// A stored graph. Keys follow the order the graphs were stored in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphKey(usize);

impl GraphKey {
    /// The graph with no relations. Every graph contains it, so it is the
    /// most general one (`theory.pdf`, §5.2).
    pub const EPSILON: Self = Self(0);
}

impl Key for ConceptKey {
    fn new(position: usize) -> Self { Self(position) }
    fn position(self) -> usize { self.0 }
}

impl Key for RelationKey {
    fn new(position: usize) -> Self { Self(position) }
    fn position(self) -> usize { self.0 }
}

impl Key for GraphKey {
    fn new(position: usize) -> Self { Self(position) }
    fn position(self) -> usize { self.0 }
}

/// Values that are each kept once, in the order they came.
#[derive(Debug)]
pub(crate) struct Store<K, T> {
    values: Vec<T>,
    /// Every key, in the order of their values, for binary search.
    sorted: Vec<K>,
}

impl<K: Key, T: Ord> Store<K, T> {
    /// A store with no values.
    pub(crate) fn new() -> Self {
        Self {
            values: Vec::new(),
            sorted: Vec::new(),
        }
    }

    /// Adds `value`, or finds the equal one, and returns its key.
    pub(crate) fn add(&mut self, value: T) -> K {
        match self.sorted.binary_search_by(|&key| self[key].cmp(&value)) {
            Ok(place) => self.sorted[place],
            Err(place) => {
                let key = K::new(self.values.len());
                self.values.push(value);
                self.sorted.insert(place, key);
                key
            }
        }
    }

    /// The number of values.
    pub(crate) fn len(&self) -> usize { self.values.len() }

    /// The values and their keys, in key order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (K, &T)> {
        self.values
            .iter()
            .enumerate()
            .map(|(position, value)| (K::new(position), value))
    }
}

impl<K: Key, T> Index<K> for Store<K, T> {
    type Output = T;

    fn index(&self, key: K) -> &T { &self.values[key.position()] }
}

/// Every graph as its relations' keys, packed end to end in one list.
///
/// `[R0]`, `[R0, R1]` -> relations `R0 R0 R1`, bounds `0 1 3`
#[derive(Debug)]
pub(crate) struct Graphs {
    relations: Vec<RelationKey>,
    /// Where each graph starts, then where the last one ends.
    bounds: Vec<usize>,
}

impl Graphs {
    /// Only [`GraphKey::EPSILON`].
    pub(crate) fn new() -> Self {
        Self {
            relations: Vec::new(),
            bounds: vec![0, 0],
        }
    }

    /// Adds the graph of `relations` after the others, and returns its
    /// key.
    pub(crate) fn push(
        &mut self,
        relations: &BTreeSet<RelationKey>,
    ) -> GraphKey {
        let key = GraphKey::new(self.len());
        self.relations.extend(relations);
        self.bounds.push(self.relations.len());
        key
    }

    /// The number of graphs, epsilon included.
    pub(crate) fn len(&self) -> usize { self.bounds.len() - 1 }
}

/// A graph's relations, sorted by key, with each one once.
impl Index<GraphKey> for Graphs {
    type Output = [RelationKey];

    fn index(&self, key: GraphKey) -> &[RelationKey] {
        let start = key.position();
        &self.relations[self.bounds[start]..self.bounds[start + 1]]
    }
}
