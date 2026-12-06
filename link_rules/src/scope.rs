//! The names of the rule or concept being lowered, and which of them are
//! surely saved at each point of its walk, so a name can't be used before
//! it is saved. A name is surely saved once a save outside every choice
//! and repetition has run. Inside one, a [`NestedScope`] saves.

use std::collections::BTreeSet;
use std::iter;

use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, ConceptSlots, Move, Origin, Path, Rename, Slot, Trip,
    Walk,
};
use crate::token::Ident;

/// A concept's slots, in this order. A call gives each one a new slot in
/// the rule that calls it.
const CONCEPT_NAMES: [&str; 3] = ["", "words", "quantity"];

/// The word the caller passes.
const PARAMETER: Slot = Slot(0);

/// The words that name the concept.
const WORDS: Slot = Slot(1);

/// The words that count it.
const QUANTITY: Slot = Slot(2);

/// The names of one rule or concept. `K` says which, and holds what only
/// that kind keeps.
pub(crate) struct Scope<'s, K: ScopeKind<'s>> {
    /// Slot `i` is named `names[i]`. A concept call adds unnamed slots,
    /// which no written name can match.
    names: Vec<&'s str>,
    /// What only this kind of scope keeps.
    kind: K,
}

impl<'s, K: ScopeKind<'s>> Scope<'s, K> {
    /// The slot named `name`, if the scope has one.
    fn slot_of(&self, name: &str) -> Option<Slot> {
        self.names
            .iter()
            .position(|known| *known == name)
            .map(Slot::new)
    }

    /// The slot that `@name` or `concept(name)` reads, which every way
    /// here must have saved.
    pub(crate) fn saved_slot(
        &self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        K::saved_slot(self, name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

impl<'s> Scope<'s, Rule> {
    /// A rule's scope, with no names yet.
    pub(crate) fn rule() -> Self {
        Self {
            names: Vec::new(),
            kind: Rule,
        }
    }

    /// Gives `name` the next slot.
    fn push(&mut self, name: &'s str) -> Slot {
        self.names.push(name);
        Slot::new(self.names.len() - 1)
    }

    /// How many slots the rule uses, its concepts' included.
    pub(crate) fn slots(&self) -> u16 { self.names.len() as u16 }

    /// A call of the concept whose walk is `concept`, from the word saved
    /// to `word`. The concept's parameter, `words` and `quantity` get new
    /// slots after the rule's, and the parameter starts as `word`.
    ///
    /// `noun(subj) -> @subj:head', then noun's walk on head', words',
    /// quantity'`
    pub(crate) fn concept_call<R: LinkRelation>(
        &mut self,
        concept: &Walk<R, Slot>,
        word: Slot,
    ) -> ConceptCall<R> {
        // In the order of `CONCEPT_NAMES`, so a concept's slot indexes it.
        // An empty name, because a written name is never empty.
        let call_slots = [self.push(""), self.push(""), self.push("")];
        let [parameter, words, quantity] = call_slots;
        let pass_word = Trip {
            origin: Origin::Saved(word),
            path: Path(vec![Move::Save(parameter)]),
        };
        let body = concept.renamed(&|slot| call_slots[slot.index()]);
        ConceptCall {
            walk: Walk {
                trips: iter::once(pass_word).chain(body.trips).collect(),
            },
            slots: ConceptSlots { words, quantity },
        }
    }
}

impl<'s> Scope<'s, Concept> {
    /// A concept's scope, where `parameter` is already saved.
    pub(crate) fn concept(parameter: &'s str) -> Self {
        let mut names = CONCEPT_NAMES.to_vec();
        names[PARAMETER.index()] = parameter;
        Self {
            names,
            kind: Concept {
                saved: BTreeSet::from([PARAMETER]),
            },
        }
    }

    /// The slot of one of the concept's three names.
    fn known_slot(&self, name: &str) -> Result<Slot, ErrorKind> {
        self.slot_of(name)
            .ok_or_else(|| ErrorKind::UnknownConceptName {
                name: name.to_owned(),
                parameter: self.names[PARAMETER.index()].to_owned(),
            })
    }

    /// Whether the concept is sure to save `words`.
    pub(crate) fn saves_words(&self) -> bool {
        self.kind.saved.contains(&WORDS)
    }
}

/// How a kind of scope turns a written name into a slot.
pub(crate) trait ScopeKind<'s>: Sized {
    /// The slot that `:name` saves to outside every choice and
    /// repetition, after which the name is surely saved.
    fn save(
        scope: &mut Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind>;

    /// The slot that `:name` saves to inside a choice or a repetition,
    /// which doesn't make the name surely saved.
    fn save_nested(
        scope: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind>;

    /// The slot that `@name` or `concept(name)` reads, which is surely
    /// saved.
    fn saved_slot(
        scope: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind>;
}

/// A rule's scope. A name gets its slot when it is saved outside every
/// choice and repetition, so every name the rule has is saved.
pub(crate) struct Rule;

impl<'s> ScopeKind<'s> for Rule {
    /// The name's slot, or the next one the first time it is saved.
    fn save(
        scope: &mut Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        Ok(scope.slot_of(name).unwrap_or_else(|| scope.push(name)))
    }

    /// An error, because a rule saves only outside every choice and
    /// repetition.
    fn save_nested(
        _: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        Err(ErrorKind::NestedSave(name.to_owned()))
    }

    fn saved_slot(
        scope: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        scope
            .slot_of(name)
            .ok_or_else(|| ErrorKind::UnsavedName(name.to_owned()))
    }
}

/// A concept's scope, which names its parameter, `words` and `quantity`.
pub(crate) struct Concept {
    /// The slots saved outside every choice and repetition so far, the
    /// parameter included. A `BTreeSet`, so nothing depends on hash
    /// order.
    saved: BTreeSet<Slot>,
}

impl<'s> ScopeKind<'s> for Concept {
    fn save(
        scope: &mut Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        let slot = scope.known_slot(name)?;
        scope.kind.saved.insert(slot);
        Ok(slot)
    }

    /// `words` or `quantity`, which a concept may save anywhere.
    fn save_nested(
        scope: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        let slot = scope.known_slot(name)?;
        matches!(slot, WORDS | QUANTITY)
            .then_some(slot)
            .ok_or_else(|| ErrorKind::NestedSave(name.to_owned()))
    }

    fn saved_slot(
        scope: &Scope<'s, Self>,
        name: &'s str,
    ) -> Result<Slot, ErrorKind> {
        let slot = scope.known_slot(name)?;
        scope
            .kind
            .saved
            .contains(&slot)
            .then_some(slot)
            .ok_or_else(|| ErrorKind::UnsavedName(name.to_owned()))
    }
}

/// A scope that `:name` saves to. Paths lower with one, because the only
/// move that uses a name is a save.
pub(crate) trait SaveName<'s> {
    /// The kind of the scope it saves to.
    type Kind: ScopeKind<'s>;

    /// This scope, seen from inside a choice or a repetition.
    fn nested(&self) -> NestedScope<'_, 's, Self::Kind>;

    /// The slot that `:name` saves to.
    fn save(&mut self, name: Ident<'s>) -> Result<Slot, SpannedError>;
}

impl<'s, K: ScopeKind<'s>> SaveName<'s> for Scope<'s, K> {
    type Kind = K;

    fn nested(&self) -> NestedScope<'_, 's, K> { NestedScope(self) }

    fn save(&mut self, name: Ident<'s>) -> Result<Slot, SpannedError> {
        K::save(self, name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}

/// A scope seen from inside a choice or a repetition, which the walk may
/// skip. Its saves change nothing, so it only borrows the scope.
pub(crate) struct NestedScope<'n, 's, K: ScopeKind<'s>>(&'n Scope<'s, K>);

impl<'s, K: ScopeKind<'s>> SaveName<'s> for NestedScope<'_, 's, K> {
    type Kind = K;

    fn nested(&self) -> NestedScope<'_, 's, K> { NestedScope(self.0) }

    fn save(&mut self, name: Ident<'s>) -> Result<Slot, SpannedError> {
        K::save_nested(self.0, name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))
    }
}
