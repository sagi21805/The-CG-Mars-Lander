//! The names of the rule or concept being lowered, and which of them are
//! surely saved at each point of its walk, so a name can't be used before
//! it is saved. A name is surely saved once a save outside every
//! repetition has run. Inside one, a [`NestedScope`] saves.

use extend::ext;

use crate::error::{ErrorKind, SpannedError};
use crate::syntax::Ident;

/// The names of a rule or a concept being lowered, and which of them are
/// surely saved.
pub(super) trait Scope<'s> {
    /// What a written name lowers to.
    type Name: Copy;

    /// The name that `:name` saves to outside every repetition, after
    /// which it is surely saved.
    fn save(&mut self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `:name` saves to inside a repetition, which doesn't
    /// make it surely saved.
    fn save_nested(&self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `@name` or `concept(name)` reads, which is surely
    /// saved.
    fn read(&self, name: &'s str) -> Result<Self::Name, ErrorKind>;
}

/// Reading saved names, with the place they are written for errors.
#[ext(name = ReadName)]
pub(super) impl<'s, S: Scope<'s>> S {
    /// The name that `@name` or `concept(name)` reads.
    fn read_name(&self, name: Ident<'s>) -> Result<S::Name, SpannedError> {
        self.read(name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

/// A scope that a path lowers with. The only move that uses a name is a
/// save, so it only saves.
pub(super) trait PathScope<'s> {
    /// What a written name lowers to.
    type Name: Copy;

    /// The scope it saves to.
    type Scope: Scope<'s, Name = Self::Name>;

    /// This scope, seen from inside a repetition.
    fn nested(&self) -> NestedScope<'_, Self::Scope>;

    /// The name that `:name` saves to.
    fn save(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Self::Name, SpannedError>;
}

impl<'s, S: Scope<'s>> PathScope<'s> for S {
    type Name = <S as Scope<'s>>::Name;
    type Scope = S;

    fn nested(&self) -> NestedScope<'_, S> { NestedScope(self) }

    fn save(&mut self, name: Ident<'s>) -> Result<S::Name, SpannedError> {
        Scope::save(self, name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

/// A scope seen from inside a repetition, which the walk may skip. Its
/// saves change nothing, so it only borrows the scope.
pub(super) struct NestedScope<'n, S>(&'n S);

impl<'s, S: Scope<'s>> PathScope<'s> for NestedScope<'_, S> {
    type Name = S::Name;
    type Scope = S;

    fn nested(&self) -> NestedScope<'_, S> { NestedScope(self.0) }

    fn save(&mut self, name: Ident<'s>) -> Result<S::Name, SpannedError> {
        self.0
            .save_nested(name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}
