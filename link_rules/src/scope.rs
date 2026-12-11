//! The names of the rule or concept being lowered, and which of them are
//! surely saved at each point of its walk, so a name can't be used before
//! it is saved. A name is surely saved once a save outside every choice
//! and repetition has run. Inside one, a [`NestedScope`] saves.

use std::collections::BTreeSet;

use extend::ext;
use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, ConceptName, ConceptSlots, Rename, Slot, Walk,
};
use crate::token::Ident;

/// The names of a rule or a concept being lowered, and which of them are
/// surely saved.
pub(crate) trait Scope<'s> {
    /// What a written name lowers to.
    type Name: Copy;

    /// The name that `:name` saves to outside every choice and
    /// repetition, after which it is surely saved.
    fn save(&mut self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `:name` saves to inside a choice or a repetition,
    /// which doesn't make it surely saved.
    fn save_nested(&self, name: &'s str) -> Result<Self::Name, ErrorKind>;

    /// The name that `@name` or `concept(name)` reads, which is surely
    /// saved.
    fn saved(&self, name: &'s str) -> Result<Self::Name, ErrorKind>;
}

/// A rule's names, each a slot. A name gets its slot when it is saved
/// outside every choice and repetition, so every name the rule has is
/// saved.
pub(crate) struct RuleScope<'s> {
    /// Slot `i` is named `names[i]`. A concept call's slots have no name.
    names: Vec<Option<&'s str>>,
}

impl<'s> RuleScope<'s> {
    /// A rule's scope, with no names yet.
    pub(crate) fn new() -> Self { Self { names: Vec::new() } }

    /// The slot named `name`, if the rule has one.
    fn slot_of(&self, name: &str) -> Option<Slot> {
        self.names
            .iter()
            .position(|known| *known == Some(name))
            .map(Slot::new)
    }

    /// Gives `name` the next slot.
    fn push(&mut self, name: Option<&'s str>) -> Slot {
        self.names.push(name);
        Slot::new(self.names.len() - 1)
    }

    /// How many slots the rule uses, its concepts' included.
    pub(crate) fn slots(&self) -> u16 {
        u16::try_from(self.names.len())
            .expect("`push` gave every slot a `u16` index")
    }

    /// A call of the concept whose walk is `concept`, from the word saved
    /// to `word`. The concept's parameter becomes `word`, and its `words`
    /// and `quantity` get new slots after the rule's.
    ///
    /// `noun(subj)` -> noun's walk with head -> subj, words -> words',
    /// quantity -> quantity'
    pub(crate) fn concept_call<R: LinkRelation>(
        &mut self,
        concept: &Walk<R, ConceptName>,
        word: Slot,
    ) -> ConceptCall<R> {
        let slots = ConceptSlots {
            words: self.push(None),
            quantity: self.push(None),
        };
        let walk = concept.renamed(&|name| match name {
            ConceptName::Parameter => word,
            ConceptName::Words => slots.words,
            ConceptName::Quantity => slots.quantity,
        });
        ConceptCall { walk, slots }
    }
}

impl<'s> Scope<'s> for RuleScope<'s> {
    type Name = Slot;

    /// The name's slot, or the next one the first time it is saved.
    fn save(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
        Ok(self.slot_of(name).unwrap_or_else(|| self.push(Some(name))))
    }

    /// An error, because a rule saves only outside every choice and
    /// repetition.
    fn save_nested(&self, name: &'s str) -> Result<Slot, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }

    fn saved(&self, name: &'s str) -> Result<Slot, ErrorKind> {
        self.slot_of(name)
            .ok_or_else(|| ErrorKind::UnsavedName(name.to_owned()))
    }
}

/// A concept's names, which are its parameter, `words` and `quantity`.
pub(crate) struct ConceptScope<'s> {
    /// What the concept calls the caller's word.
    parameter: &'s str,
    /// The names saved outside every choice and repetition so far, the
    /// parameter included. A `BTreeSet`, so nothing depends on hash
    /// order.
    saved: BTreeSet<ConceptName>,
}

impl<'s> ConceptScope<'s> {
    /// A concept's scope, where `parameter` is already saved. The
    /// parameter can't be `words` or `quantity`, which would make the
    /// input and an output one name.
    pub(crate) fn new(parameter: Ident<'s>) -> Result<Self, SpannedError> {
        if ConceptName::output(parameter.text).is_some() {
            let kind = ErrorKind::DuplicateName(parameter.text.to_owned());
            return Err(SpannedError::new(parameter.at, kind));
        }
        Ok(Self {
            parameter: parameter.text,
            saved: BTreeSet::from([ConceptName::Parameter]),
        })
    }

    /// The concept's name for `name`.
    fn name_of(&self, name: &str) -> Result<ConceptName, ErrorKind> {
        if name == self.parameter {
            return Ok(ConceptName::Parameter);
        }
        ConceptName::output(name).ok_or_else(|| {
            ErrorKind::UnknownConceptName {
                name: name.to_owned(),
                parameter: self.parameter.to_owned(),
            }
        })
    }

    /// `words` or `quantity`, the names a concept saves to. Its parameter
    /// is the caller's word, so it can't be saved to.
    fn output_of(&self, name: &str) -> Result<ConceptName, ErrorKind> {
        let output = self.name_of(name)?;
        (output != ConceptName::Parameter)
            .then_some(output)
            .ok_or_else(|| ErrorKind::ParameterSave(name.to_owned()))
    }

    /// Whether the concept is sure to save `words`.
    pub(crate) fn saves_words(&self) -> bool {
        self.saved.contains(&ConceptName::Words)
    }
}

impl<'s> Scope<'s> for ConceptScope<'s> {
    type Name = ConceptName;

    fn save(&mut self, name: &'s str) -> Result<ConceptName, ErrorKind> {
        let output = self.output_of(name)?;
        self.saved.insert(output);
        Ok(output)
    }

    /// `words` or `quantity`, which a concept may save anywhere.
    fn save_nested(
        &self,
        name: &'s str,
    ) -> Result<ConceptName, ErrorKind> {
        self.output_of(name)
    }

    fn saved(&self, name: &'s str) -> Result<ConceptName, ErrorKind> {
        let known = self.name_of(name)?;
        self.saved
            .contains(&known)
            .then_some(known)
            .ok_or_else(|| ErrorKind::UnsavedName(name.to_owned()))
    }
}

/// Reading saved names, with the place they are written for errors.
#[ext(name = ReadName)]
pub(crate) impl<'s, S: Scope<'s>> S {
    /// The name that `@name` or `concept(name)` reads.
    fn saved_name(
        &self,
        name: Ident<'s>,
    ) -> Result<S::Name, SpannedError> {
        self.saved(name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

/// A scope that `:name` saves to. Paths lower with one, because the only
/// move that uses a name is a save.
pub(crate) trait SaveName<'s> {
    /// What a written name lowers to.
    type Name: Copy;

    /// The scope it saves to.
    type Scope: Scope<'s, Name = Self::Name>;

    /// This scope, seen from inside a choice or a repetition.
    fn nested(&self) -> NestedScope<'_, Self::Scope>;

    /// The name that `:name` saves to.
    fn save(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Self::Name, SpannedError>;
}

impl<'s, S: Scope<'s>> SaveName<'s> for S {
    type Name = <S as Scope<'s>>::Name;
    type Scope = S;

    fn nested(&self) -> NestedScope<'_, S> { NestedScope(self) }

    fn save(&mut self, name: Ident<'s>) -> Result<S::Name, SpannedError> {
        Scope::save(self, name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

/// A scope seen from inside a choice or a repetition, which the walk may
/// skip. Its saves change nothing, so it only borrows the scope.
pub(crate) struct NestedScope<'n, S>(&'n S);

impl<'s, S: Scope<'s>> SaveName<'s> for NestedScope<'_, S> {
    type Name = S::Name;
    type Scope = S;

    fn nested(&self) -> NestedScope<'_, S> { NestedScope(self.0) }

    fn save(&mut self, name: Ident<'s>) -> Result<S::Name, SpannedError> {
        self.0
            .save_nested(name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}
