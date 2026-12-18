//! The names a rule or concept being lowered saves to, and which of them
//! are surely saved, so a rule's relation reads only saved names and a
//! concept surely saves `words`. A name is surely saved once a save
//! outside every repetition has run.

use crate::error::{ErrorKind, SpannedError};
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
