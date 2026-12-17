//! A rule's names, each a slot.

use link_grammar::LinkRelation;

use super::scope::Scope;
use crate::error::ErrorKind;
use crate::hir::{
    ConceptCall, ConceptParameters, ConceptSlots, Rename, Slot, Walk,
};

/// A rule's names, each a slot. A name gets its slot when it is saved
/// outside every repetition, so every name the rule has is saved.
pub(super) struct RuleScope<'s> {
    /// Slot `i` is named `names[i]`. A concept call's slots have no name.
    names: Vec<Option<&'s str>>,
}

impl<'s> RuleScope<'s> {
    /// A rule's scope, with no names yet.
    pub(super) fn new() -> Self { Self { names: Vec::new() } }

    /// The slot named `name`, if the rule has one.
    fn slot_named(&self, name: &str) -> Option<Slot> {
        self.names
            .iter()
            .position(|known| *known == Some(name))
            .map(Slot::new)
    }

    /// The next slot, named `name`.
    fn new_slot(&mut self, name: Option<&'s str>) -> Slot {
        self.names.push(name);
        Slot::new(self.names.len() - 1)
    }

    /// A call of the concept whose walk is `concept`, from the word saved
    /// to `word`. The concept's parameter becomes `word`, and its `words`
    /// and `quantity` get new slots after the rule's.
    ///
    /// `noun(subj)` -> noun's walk with head -> subj, words -> words',
    /// quantity -> quantity'
    pub(super) fn concept_call<R: LinkRelation>(
        &mut self,
        concept: &Walk<R, ConceptParameters>,
        word: Slot,
    ) -> ConceptCall<R> {
        let slots = ConceptSlots {
            words: self.new_slot(None),
            quantity: self.new_slot(None),
        };
        let walk = concept.renamed(&|parameter| match parameter {
            ConceptParameters::Parameter => word,
            ConceptParameters::Words => slots.words,
            ConceptParameters::Quantity => slots.quantity,
        });
        ConceptCall { walk, slots }
    }
}

impl<'s> Scope<'s> for RuleScope<'s> {
    type Name = Slot;

    /// The name's slot, or the next one the first time it is saved.
    fn save(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
        Ok(self
            .slot_named(name)
            .unwrap_or_else(|| self.new_slot(Some(name))))
    }

    /// An error, because a rule saves only outside every repetition.
    fn save_nested(&self, name: &'s str) -> Result<Slot, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }

    /// The slot that `concept(name)` reads, because a rule's trips start
    /// only at `^`.
    fn read(&self, name: &'s str) -> Result<Slot, ErrorKind> {
        self.slot_named(name)
            .ok_or_else(|| ErrorKind::UnsavedName(name.to_owned()))
    }
}
