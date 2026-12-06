//! The names of the rule or concept being lowered, and what is surely
//! saved at each point of its walk, so a name can't be used before it is
//! saved. A name is surely saved once a save outside every choice and
//! repetition has run.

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

/// The names of one rule or concept, and what every way to the current
/// point has saved.
pub(crate) struct Scope<'s> {
    /// Slot `i` is named `names[i]`. A concept call adds unnamed slots,
    /// which no written name can match.
    names: Vec<&'s str>,
    /// The slots saved outside every choice and repetition so far. A
    /// `BTreeSet`, so nothing depends on hash order.
    saved: BTreeSet<Slot>,
    /// How many choices and repetitions hold the current move.
    nesting: u32,
    /// Which names the scope accepts.
    kind: ScopeKind,
}

impl<'s> Scope<'s> {
    /// A rule's scope, with no names yet.
    pub(crate) fn rule() -> Self {
        Self {
            names: Vec::new(),
            saved: BTreeSet::new(),
            nesting: 0,
            kind: ScopeKind::Rule,
        }
    }

    /// A concept's scope, where `parameter` is already saved.
    pub(crate) fn concept(parameter: &'s str) -> Self {
        let mut names = CONCEPT_NAMES.to_vec();
        names[PARAMETER.index()] = parameter;
        Self {
            names,
            saved: BTreeSet::from([PARAMETER]),
            nesting: 0,
            kind: ScopeKind::Concept,
        }
    }

    /// The slot of `name`. A rule numbers a name the first time it sees
    /// it, and a concept knows only its own three.
    fn slot_of(&mut self, name: &'s str) -> Result<Slot, ErrorKind> {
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
    pub(crate) fn slots(&self) -> u16 { self.names.len() as u16 }

    /// Whether a concept is sure to save `words`.
    pub(crate) fn saves_words(&self) -> bool {
        self.saved.contains(&WORDS)
    }

    /// What `lower` lowers, as the inside of a choice or a repetition.
    pub(crate) fn nested<T>(
        &mut self,
        lower: impl FnOnce(&mut Self) -> Result<T, SpannedError>,
    ) -> Result<T, SpannedError> {
        self.nesting += 1;
        let lowered = lower(self);
        self.nesting -= 1;
        lowered
    }

    /// The slot that `:name` saves to. Outside every choice and
    /// repetition, the name is saved from now on. Inside one, only a
    /// concept's `words` and `quantity` may be saved.
    pub(crate) fn save(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        let error = |kind| SpannedError::new(name.at, kind);
        let slot = self.slot_of(name.text).map_err(error)?;
        if self.nesting == 0 {
            self.saved.insert(slot);
        } else if !self.is_output(slot) {
            let kind = ErrorKind::NestedSave(name.text.to_owned());
            return Err(error(kind));
        }
        Ok(slot)
    }

    /// Whether `slot` is a concept's `words` or `quantity`, which a
    /// concept may save anywhere.
    fn is_output(&self, slot: Slot) -> bool {
        self.kind == ScopeKind::Concept && matches!(slot, WORDS | QUANTITY)
    }

    /// The slot that `@name` or `concept(name)` reads, which every way
    /// here must have saved.
    pub(crate) fn saved_slot(
        &mut self,
        name: Ident<'s>,
    ) -> Result<Slot, SpannedError> {
        let error = |kind| SpannedError::new(name.at, kind);
        let slot = self.slot_of(name.text).map_err(error)?;
        self.saved.contains(&slot).then_some(slot).ok_or_else(|| {
            error(ErrorKind::UnsavedName(name.text.to_owned()))
        })
    }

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
        let call_slots =
            [self.new_slot(), self.new_slot(), self.new_slot()];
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

    /// A slot that no written name has, because a name is never empty.
    fn new_slot(&mut self) -> Slot {
        self.names.push("");
        Slot::new(self.names.len() - 1)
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
