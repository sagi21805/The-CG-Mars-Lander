//! A rule's names, each a slot.

use super::scope::Scope;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::Slot;
use crate::syntax::Ident;

/// A rule's names, each a slot. A name gets its slot when it is saved
/// outside every repetition, so every name the rule has is saved.
pub(super) struct RuleScope<'s> {
    /// Name `i` is in `Slot::named(i)`.
    names: Vec<&'s str>,
}

impl<'s> RuleScope<'s> {
    /// A rule's scope, with no names yet.
    pub(super) fn new() -> Self { Self { names: Vec::new() } }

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
