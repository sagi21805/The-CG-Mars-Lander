//! The names a rule or concept being read saves to, and which of them
//! are surely saved, so a rule's relation reads only saved names and a
//! concept surely saves `words`. A name is surely saved once a save
//! outside every repetition, or in a `+`, has run. A concept saves to its
//! outputs, and a rule keeps each name's word in a slot.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::token::Ident;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{ConceptOutput, Quantifier, Slot};

/// The names a rule or a concept being read saves to, and which of them
/// are surely saved.
pub(super) trait Scope<'s> {
    /// What a saved name stands for.
    type Name;

    /// The name that `:name` saves to outside every repetition, after
    /// which it is surely saved.
    fn save(&mut self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `:name` saves to in a repetition written with
    /// `quantifier`. A `?` or `*` may skip the save, so it doesn't make
    /// the name surely saved, and a `+` does.
    fn repeated_save(
        &mut self,
        name: &'s str,
        quantifier: Quantifier,
    ) -> Result<Self::Name, ErrorKind>;
}

/// What a save of `name` stands for, or its error at `name`.
pub(super) fn spanned<N>(
    name: Ident<'_>,
    saved: Result<N, ErrorKind>,
) -> Result<N, SpannedError> {
    saved.map_err(|kind| SpannedError::new(name.at, kind))
}

/// What a concept saves to, and whether it surely saves `words`.
pub(super) struct ConceptScope {
    /// Whether `words` has been saved outside every repetition, or in a
    /// `+`, so far.
    saves_words: bool,
}

impl ConceptScope {
    /// A concept's scope, which has saved nothing yet.
    pub(super) fn new() -> Self { Self { saves_words: false } }

    /// Whether the concept is sure to save `words`.
    pub(super) fn saves_words(&self) -> bool { self.saves_words }

    /// `words` or `quantity`, which a concept may save anywhere.
    fn output(name: &str) -> Result<ConceptOutput, ErrorKind> {
        ConceptOutput::try_from(name)
            .map_err(|name| ErrorKind::ConceptOutput(name.to_owned()))
    }
}

impl Scope<'_> for ConceptScope {
    type Name = ConceptOutput;

    fn save(&mut self, name: &str) -> Result<ConceptOutput, ErrorKind> {
        let output = Self::output(name)?;
        if output == ConceptOutput::Words {
            self.saves_words = true;
        }
        Ok(output)
    }

    /// A `+` always takes its first pass, so its save is surely made.
    fn repeated_save(
        &mut self,
        name: &str,
        quantifier: Quantifier,
    ) -> Result<ConceptOutput, ErrorKind> {
        match quantifier {
            Quantifier::Plus => self.save(name),
            Quantifier::Optional | Quantifier::Star => Self::output(name),
        }
    }
}

/// A rule's names, each with the slot its word is kept in. A name is
/// saved once, outside every repetition.
pub(super) struct RuleScope<'s> {
    /// Each saved name's slot. A `BTreeMap`, so nothing depends on hash
    /// order.
    slots: BTreeMap<&'s str, Slot>,
}

impl<'s> RuleScope<'s> {
    /// A rule's scope, which has saved nothing yet.
    pub(super) fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }

    /// How many names the walk saves.
    pub(super) fn len(&self) -> usize { self.slots.len() }

    /// The slot of `name`, which the relation reads, or an error when the
    /// walk never saves it.
    pub(super) fn slot(
        &self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        self.slots.get(name.text).copied().ok_or_else(|| {
            let kind = ErrorKind::UnsavedName(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }
}

impl<'s> Scope<'s> for RuleScope<'s> {
    type Name = Slot;

    /// The next free slot. A second save of `name` is an error.
    fn save(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
        let slot = Slot::new(self.slots.len());
        match self.slots.entry(name) {
            Entry::Vacant(entry) => Ok(*entry.insert(slot)),
            Entry::Occupied(_) => {
                Err(ErrorKind::SavedTwice(name.to_owned()))
            }
        }
    }

    /// An error for every quantifier, because a rule saves only outside
    /// every repetition.
    fn repeated_save(
        &mut self,
        name: &'s str,
        _: Quantifier,
    ) -> Result<Slot, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }
}
