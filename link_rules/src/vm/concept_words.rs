//! The words one concept call collects.

use std::collections::BTreeSet;

use super::linkage_graph::WordIndex;
use crate::hir::ConceptOutput;

/// The words one concept call added to each output, once each, in
/// sentence order.
#[derive(Debug, Default)]
pub(super) struct ConceptWords {
    /// The words saved to `words`.
    pub(super) words: BTreeSet<WordIndex>,
    /// The words saved to `quantity`.
    pub(super) quantity: BTreeSet<WordIndex>,
}

impl ConceptWords {
    /// Adds `word` to `output`.
    pub(super) fn add(&mut self, output: ConceptOutput, word: WordIndex) {
        match output {
            ConceptOutput::Words => self.words.insert(word),
            ConceptOutput::Quantity => self.quantity.insert(word),
        };
    }
}
