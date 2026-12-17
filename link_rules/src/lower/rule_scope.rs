//! A rule's names, each a slot.

use link_grammar::LinkRelation;

use super::scope::Scope;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    CallId, CallSite, ConceptCall, ConceptOrigin, ConceptOutput, Rename,
    Slot, Walk,
};
use crate::syntax::Ident;

/// A rule's names, each a slot, and the concepts its relation has
/// called. A name gets its slot when it is saved outside every
/// repetition, so every name the rule has is saved.
pub(super) struct RuleScope<'s> {
    /// Name `i` is in `Slot::named(i)`.
    names: Vec<&'s str>,
    /// How many concepts the relation has called so far.
    calls: u16,
}

impl<'s> RuleScope<'s> {
    /// A rule's scope, with no names and no calls yet.
    pub(super) fn new() -> Self {
        Self {
            names: Vec::new(),
            calls: 0,
        }
    }

    /// The slot named `name`, if the rule has one.
    fn slot_named(&self, name: &str) -> Option<Slot> {
        self.names
            .iter()
            .position(|known| *known == name)
            .map(Slot::named)
    }

    /// How many slots the rule uses, the anchor's included.
    pub(super) fn slots(&self) -> u16 { Slot::named(self.names.len()).0 }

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
    /// `word`. Its `@origin` becomes `word`, and its outputs the call's
    /// captures.
    ///
    /// `noun(subj)` -> noun's walk from subj's slot, saving to call 0
    pub(super) fn concept_call<R: LinkRelation>(
        &mut self,
        concept: &Walk<R, ConceptOrigin, ConceptOutput>,
        word: Slot,
    ) -> ConceptCall<R> {
        let id = CallId::new(self.calls);
        self.calls += 1;
        ConceptCall {
            walk: concept.renamed(CallSite { word, call: id }),
            id,
        }
    }
}

impl<'s> Scope<'s> for RuleScope<'s> {
    type Name = Slot;

    /// The name's slot, or the next one the first time it is saved.
    fn save(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
        Ok(self.slot_named(name).unwrap_or_else(|| {
            self.names.push(name);
            Slot::named(self.names.len() - 1)
        }))
    }

    /// An error, because a rule saves only outside every repetition.
    fn save_nested(&self, name: &'s str) -> Result<Slot, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }
}
