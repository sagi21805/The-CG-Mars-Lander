//! The names of the rule or concept being resolved, and what is surely
//! saved at each point of its walk, so a name can't be used before it is
//! saved.

use std::collections::BTreeSet;

use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, ConceptSlots, Move, Origin, Path, Slot, Trip, Walk,
};
use crate::token::Ident;

/// A concept's slots, in this order. Inlining moves them past the slots
/// of the rule that calls it.
const CONCEPT_NAMES: [&str; 3] = ["", "words", "quantity"];

/// The word the caller passes.
const PARAMETER: Slot = Slot(0);

/// The words that name the concept.
const WORDS: Slot = Slot(1);

/// The words that count it.
const QUANTITY: Slot = Slot(2);

/// The names of one rule or concept, and what every way to the current
/// point has saved.
pub(crate) struct Scope<'s> {
    /// Slot `i` is named `names[i]`. A concept call adds unnamed slots,
    /// which no written name can match.
    names: Vec<&'s str>,
    /// What every way here has saved. Resolving resets and joins it
    /// around choices and optional items.
    pub saved: Saved,
    /// Which names the scope accepts.
    kind: ScopeKind,
}

impl<'s> Scope<'s> {
    /// A rule's scope, with no names yet.
    pub(crate) fn rule() -> Self {
        Self {
            names: Vec::new(),
            saved: Saved::default(),
            kind: ScopeKind::Rule,
        }
    }

    /// A concept's scope, where `parameter` is already saved.
    pub(crate) fn concept(parameter: &'s str) -> Self {
        let mut names = CONCEPT_NAMES.to_vec();
        names[PARAMETER.index()] = parameter;
        Self {
            names,
            saved: Saved(BTreeSet::from([PARAMETER])),
            kind: ScopeKind::Concept,
        }
    }

    /// The slot of `name`. A rule numbers a name the first time it sees
    /// it, and a concept knows only its own three.
    fn slot(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
        if let Some(index) =
            self.names.iter().position(|known| *known == name)
        {
            return Ok(Slot::new(index));
        }
        match self.kind {
            ScopeKind::Rule => {
                self.names.push(name);
                Ok(Slot::new(self.names.len() - 1))
            }
            ScopeKind::Concept => Err(ErrorKind::UnknownConceptName {
                name: name.to_owned(),
                parameter: self.names[PARAMETER.index()].to_owned(),
            }),
        }
    }

    /// How many slots the scope uses.
    pub(crate) fn slots(&self) -> u16 { Slot::new(self.names.len()).0 }

    /// Whether a concept is sure to save `words`.
    pub(crate) fn saves_words(&self) -> bool { self.saved.contains(WORDS) }

    /// The slot that `:name` saves to, which is saved from now on.
    pub(crate) fn save(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        let slot = self
            .slot(name.text)
            .map_err(|kind| SpannedError::new(name.at, kind))?;
        self.saved.0.insert(slot);
        Ok(slot)
    }

    /// The slot that `@name` or `concept(name)` reads, which every way
    /// here must have saved.
    pub(crate) fn saved_slot(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        let error = |kind| SpannedError::new(name.at, kind);
        let slot = self.slot(name.text).map_err(error)?;
        match self.saved.contains(slot) {
            true => Ok(slot),
            false => {
                Err(error(ErrorKind::UnsavedName(name.text.to_owned())))
            }
        }
    }

    /// A call of the concept whose walk is `body`, from the word saved to
    /// `word`. The concept gets fresh slots after the rule's.
    ///
    /// `noun(subj) -> @subj:p, <noun's trips with slots p, w, q>`
    pub(crate) fn call<R: LinkRelation>(
        &mut self,
        body: &Walk<R, Slot>,
        word: Slot,
    ) -> ConceptCall<R> {
        let base = self.slots();
        self.names.extend([""; CONCEPT_NAMES.len()]);
        let parameter = Trip {
            origin: Origin::Saved(word),
            path: Path(vec![Move::Save(PARAMETER.shifted(base))]),
        };
        let mut walk = Walk {
            trips: vec![parameter],
        };
        walk.trips.extend(body.shifted(base).trips);
        ConceptCall {
            walk,
            slots: ConceptSlots {
                words: WORDS.shifted(base),
                quantity: QUANTITY.shifted(base),
            },
        }
    }
}

/// What the scope belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScopeKind {
    /// A rule, which numbers each new name.
    Rule,
    /// A concept, which names only its parameter, `words` and `quantity`.
    Concept,
}

/// The slots that every way to one point of a walk has saved. A
/// `BTreeSet`, so nothing depends on hash order.
#[derive(Debug, Clone, Default)]
pub(crate) struct Saved(BTreeSet<Slot>);

impl Saved {
    /// Whether every way here has saved `slot`.
    fn contains(&self, slot: Slot) -> bool { self.0.contains(&slot) }

    /// Keeps only the slots `other` has saved too, where two ways meet.
    pub(crate) fn keep_common(&mut self, other: &Self) {
        self.0.retain(|slot| other.contains(*slot));
    }
}
