//! What a concept saves to, its `words` and `quantity`.

use super::scope::Scope;
use crate::error::ErrorKind;
use crate::hir::ConceptOutput;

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
