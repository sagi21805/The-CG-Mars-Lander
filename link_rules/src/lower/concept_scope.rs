//! A concept's names, which are its parameter, `words` and `quantity`.

use super::scope::Scope;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::ConceptParameters;
use crate::syntax::Ident;

/// A concept's names, which are its parameter, `words` and `quantity`.
pub(super) struct ConceptScope<'s> {
    /// What the concept calls the caller's word.
    parameter: &'s str,
    /// Whether `words` has been saved outside every repetition so far.
    saves_words: bool,
}

impl<'s> ConceptScope<'s> {
    /// A concept's scope, which has saved nothing yet. The parameter
    /// can't be `words` or `quantity`, which would make the input and an
    /// output one name.
    pub(super) fn new(parameter: Ident<'s>) -> Result<Self, SpannedError> {
        if ConceptParameters::try_from(parameter.text).is_ok() {
            let kind = ErrorKind::DuplicateName(parameter.text.to_owned());
            return Err(SpannedError::new(parameter.at, kind));
        }
        Ok(Self {
            parameter: parameter.text,
            saves_words: false,
        })
    }

    /// `words` or `quantity`, the names a concept saves to. Its parameter
    /// is the caller's word, so it can't be saved to.
    fn output_named(
        &self,
        name: &str,
    ) -> Result<ConceptParameters, ErrorKind> {
        if name == self.parameter {
            return Err(ErrorKind::ParameterSave(name.to_owned()));
        }
        ConceptParameters::try_from(name)
            .map_err(|name| ErrorKind::ConceptOutput(name.to_owned()))
    }

    /// Whether the concept is sure to save `words`.
    pub(super) fn saves_words(&self) -> bool { self.saves_words }
}

impl<'s> Scope<'s> for ConceptScope<'s> {
    type Name = ConceptParameters;

    fn save(
        &mut self,
        name: &'s str,
    ) -> Result<ConceptParameters, ErrorKind> {
        let output = self.output_named(name)?;
        if output == ConceptParameters::Words {
            self.saves_words = true;
        }
        Ok(output)
    }

    /// `words` or `quantity`, which a concept may save anywhere.
    fn save_nested(
        &self,
        name: &'s str,
    ) -> Result<ConceptParameters, ErrorKind> {
        self.output_named(name)
    }

    /// The parameter, because a concept's trips start only there.
    fn read(&self, name: &'s str) -> Result<ConceptParameters, ErrorKind> {
        (name == self.parameter)
            .then_some(ConceptParameters::Parameter)
            .ok_or_else(|| ErrorKind::ConceptOrigin {
                name: name.to_owned(),
                parameter: self.parameter.to_owned(),
            })
    }
}
