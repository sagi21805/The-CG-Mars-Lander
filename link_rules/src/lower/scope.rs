//! The names a rule or concept being lowered saves to, and which of them
//! are surely saved, so a rule's relation reads only saved names and a
//! concept surely saves `words`. A name is surely saved once a save
//! outside every repetition has run. A concept saves to its outputs, and
//! a rule lowers each name to the calls the relation makes on it.

use std::collections::BTreeSet;

use conceptual_graphs::ConceptualRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{Calls, ConceptCall, ConceptOutput};
use crate::syntax::Ident;

/// The names a rule or a concept being lowered saves to, and which of
/// them are surely saved.
pub(super) trait Scope<'s> {
    /// What a saved name lowers to.
    type Name;

    /// The name that `:name` saves to outside every repetition, after
    /// which it is surely saved.
    fn save(&mut self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `:name` saves to inside a repetition, which the walk
    /// may skip, so it doesn't make the name surely saved.
    fn save_nested(&self, name: &'s str) -> Result<Self::Name, ErrorKind>;
}

/// What a save of `name` lowered to, or its error at `name`.
pub(super) fn spanned<N>(
    name: Ident<'_>,
    saved: Result<N, ErrorKind>,
) -> Result<N, SpannedError> {
    saved.map_err(|kind| SpannedError::new(name.at, kind))
}

/// What a concept saves to, and whether it surely saves `words`.
pub(super) struct ConceptScope {
    /// Whether `words` has been saved outside every repetition so far.
    saves_words: bool,
}

impl ConceptScope {
    /// A concept's scope, which has saved nothing yet.
    pub(super) fn new() -> Self { Self { saves_words: false } }

    /// Whether the concept is sure to save `words`.
    pub(super) fn saves_words(&self) -> bool { self.saves_words }
}

impl Scope<'_> for ConceptScope {
    type Name = ConceptOutput;

    fn save(&mut self, name: &str) -> Result<ConceptOutput, ErrorKind> {
        let output = self.save_nested(name)?;
        if output == ConceptOutput::Words {
            self.saves_words = true;
        }
        Ok(output)
    }

    /// `words` or `quantity`, which a concept may save anywhere.
    fn save_nested(&self, name: &str) -> Result<ConceptOutput, ErrorKind> {
        ConceptOutput::try_from(name)
            .map_err(|name| ErrorKind::ConceptOutput(name.to_owned()))
    }
}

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
