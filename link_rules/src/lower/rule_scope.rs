//! A rule's names, each a slot.

use link_grammar::LinkRelation;

use super::scope::Scope;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    CallSite, ConceptCall, ConceptOrigin, ConceptOutput, ConceptSlots,
    Rename, Slot, Walk,
};
use crate::syntax::Ident;

/// A rule's names, each a slot. A name gets its slot when it is saved
/// outside every repetition, so every name the rule has is saved.
pub(super) struct RuleScope<'s> {
    /// Name `i` is in `Slot::named(i)`. A concept call's slots have no
    /// name.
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
            .map(Slot::named)
    }

    /// The next slot, named `name`.
    fn new_slot(&mut self, name: Option<&'s str>) -> Slot {
        self.names.push(name);
        Slot::named(self.names.len() - 1)
    }

    /// The slot that `concept(name)` starts from.
    pub(super) fn read(
        &self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        self.slot_named(name.text).ok_or_else(|| {
            let kind = ErrorKind::UnsavedName(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }

    /// A call of the concept whose walk is `concept`, from the word in
    /// `word`. Its `@origin` becomes `word`, and its `words` and
    /// `quantity` get new slots after the rule's.
    ///
    /// `noun(subj)` -> noun's walk from subj's slot, with words -> words',
    /// quantity -> quantity'
    pub(super) fn concept_call<R: LinkRelation>(
        &mut self,
        concept: &Walk<R, ConceptOrigin, ConceptOutput>,
        word: Slot,
    ) -> ConceptCall<R> {
        let slots = ConceptSlots {
            words: self.new_slot(None),
            quantity: self.new_slot(None),
        };
        ConceptCall {
            walk: concept.renamed(CallSite {
                word,
                outputs: slots,
            }),
            slots,
        }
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
}
