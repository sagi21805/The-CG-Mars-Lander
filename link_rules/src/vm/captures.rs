//! What a walk has saved.

use std::collections::BTreeSet;

use super::linkage_graph::WordIndex;
use crate::hir::Slot;

/// Every save along the current path, in the order they were made.
#[derive(Debug, Default)]
pub(super) struct Captures(Vec<Save>);

impl Captures {
    /// Saves `word` to `slot`.
    pub(super) fn save(&mut self, slot: Slot, word: WordIndex) {
        self.0.push(Save { slot, word });
    }

    /// How many saves the path has made.
    pub(super) fn count(&self) -> usize { self.0.len() }

    /// Drops every save after the first `count`.
    pub(super) fn keep_first(&mut self, count: usize) {
        self.0.truncate(count);
    }

    /// The latest word saved to `slot`, for `@name`.
    pub(super) fn last(&self, slot: Slot) -> Option<WordIndex> {
        self.0
            .iter()
            .rfind(|save| save.slot == slot)
            .map(|save| save.word)
    }

    /// Every word saved to `slot`, once each, in sentence order.
    pub(super) fn words(&self, slot: Slot) -> BTreeSet<WordIndex> {
        self.0
            .iter()
            .filter(|save| save.slot == slot)
            .map(|save| save.word)
            .collect()
    }
}

/// One word saved to one name.
#[derive(Debug)]
struct Save {
    /// The name.
    slot: Slot,
    /// The word.
    word: WordIndex,
}
