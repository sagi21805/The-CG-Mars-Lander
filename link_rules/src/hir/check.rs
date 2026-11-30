//! The check that no name is used before it is saved.

use std::collections::BTreeSet;

use link_grammar::LinkRelation;

use super::{Hir, Origin, Slot};

/// The slots that every way to one point of a walk has saved.
#[derive(Debug, Clone, Default)]
pub(super) struct Saved(BTreeSet<Slot>);

impl Saved {
    /// Only `slot` saved, as a concept starts with its parameter.
    pub(super) fn of(slot: Slot) -> Self { Self(BTreeSet::from([slot])) }

    /// Whether every way here has saved `slot`.
    pub(super) fn contains(&self, slot: Slot) -> bool {
        self.0.contains(&slot)
    }

    /// What is saved after `hir`, or the slot of the first `@name` that
    /// may run before its save.
    pub(super) fn after<R: LinkRelation>(
        mut self,
        hir: &Hir<R>,
    ) -> Result<Self, Slot> {
        match hir {
            Hir::Origin(Origin::Saved(slot)) if !self.contains(*slot) => {
                Err(*slot)
            }
            Hir::Origin(_) | Hir::Step { .. } => Ok(self),
            Hir::Save(slot) => {
                self.0.insert(*slot);
                Ok(self)
            }
            Hir::Sequence(parts) => {
                parts.iter().try_fold(self, Self::after)
            }
            Hir::Choice(alternatives) => self.after_any(alternatives),
            // The item may not run, so it saves nothing for sure.
            Hir::Repeat { item, min: 0, .. } => {
                self.clone().after(item)?;
                Ok(self)
            }
            Hir::Repeat { item, .. } => self.after(item),
        }
    }

    /// What every one of `alternatives` saves.
    fn after_any<R: LinkRelation>(
        self,
        alternatives: &[Hir<R>],
    ) -> Result<Self, Slot> {
        let mut each = alternatives
            .iter()
            .map(|alternative| self.clone().after(alternative));
        let mut common =
            each.next().expect("a choice has an alternative")?;
        for saved in each {
            let saved = saved?;
            common.0.retain(|slot| saved.contains(*slot));
        }
        Ok(common)
    }
}
