//! A rule's names, each lowered to the calls the relation makes on it.

use std::collections::BTreeSet;

use conceptual_graphs::ConceptualRelation;

use super::scope::Scope;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{Calls, ConceptCall};
use crate::syntax::Ident;

/// A rule's names, by the calls the relation makes on each. A name is
/// saved once, outside every repetition.
pub(super) struct RuleScope<'r, 's> {
    /// Each field's saved name and call, in field order.
    reads: &'r ConceptualRelation<FieldCall<'s>>,
    /// The names saved so far.
    saved: BTreeSet<&'s str>,
}

impl<'r, 's> RuleScope<'r, 's> {
    /// A rule's scope for the relation's `reads`, with nothing saved yet.
    pub(super) fn new(
        reads: &'r ConceptualRelation<FieldCall<'s>>,
    ) -> Self {
        Self {
            reads,
            saved: BTreeSet::new(),
        }
    }

    /// An error at the first name the relation reads that the walk never
    /// saves.
    pub(super) fn check_saved(&self) -> Result<(), SpannedError> {
        let unsaved = self
            .reads
            .arguments()
            .into_iter()
            .find(|read| !self.saved.contains(read.word.text));
        match unsaved {
            Some(read) => {
                let kind =
                    ErrorKind::UnsavedName(read.word.text.to_owned());
                Err(SpannedError::new(read.word.at, kind))
            }
            None => Ok(()),
        }
    }
}

impl<'s> Scope<'s> for RuleScope<'_, 's> {
    type Name = Calls;

    /// The calls on `name`, in field order. A second save of it is an
    /// error.
    fn save(&mut self, name: &'s str) -> Result<Calls, ErrorKind> {
        if !self.saved.insert(name) {
            return Err(ErrorKind::SavedTwice(name.to_owned()));
        }
        Ok(Calls(
            self.reads
                .arguments()
                .into_iter()
                .filter(|read| read.word.text == name)
                .map(|read| read.call)
                .collect(),
        ))
    }

    /// An error, because a rule saves only outside every repetition.
    fn save_nested(&self, name: &'s str) -> Result<Calls, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }
}

/// One field of a relation, as the saved name it reads and the call that
/// fills it.
///
/// `noun(subj)` as the first field -> `subj`, noun as call 0
#[derive(Debug, Clone, Copy)]
pub(super) struct FieldCall<'s> {
    /// The saved name the concept starts from.
    pub word: Ident<'s>,
    /// The call.
    pub call: ConceptCall,
}
