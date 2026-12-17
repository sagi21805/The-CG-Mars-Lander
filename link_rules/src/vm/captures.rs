//! What the concept calls of a walk have collected.

use std::collections::BTreeSet;

use super::linkage_graph::WordIndex;
use crate::hir::Capture;

/// Every word added to a concept call's output along the current path,
/// in the order they were added.
#[derive(Debug, Default)]
pub(super) struct Captures(Vec<Captured>);

impl Captures {
    /// Adds `word` to `capture`.
    pub(super) fn add(&mut self, capture: Capture, word: WordIndex) {
        self.0.push(Captured { capture, word });
    }

    /// How many words the path has added.
    pub(super) fn count(&self) -> usize { self.0.len() }

    /// Drops every word added after the first `count`.
    pub(super) fn keep_first(&mut self, count: usize) {
        self.0.truncate(count);
    }

    /// Every word added to `capture`, once each, in sentence order.
    pub(super) fn words(&self, capture: Capture) -> BTreeSet<WordIndex> {
        self.0
            .iter()
            .filter(|captured| captured.capture == capture)
            .map(|captured| captured.word)
            .collect()
    }
}

/// One word added to one concept call's output.
#[derive(Debug)]
struct Captured {
    /// The call's output.
    capture: Capture,
    /// The word.
    word: WordIndex,
}
