//! Turns a parsed file into the checked HIR. [`Lower`] turns names into
//! slots, and each concept a relation calls is inlined into its rule.

use std::collections::{BTreeMap, BTreeSet};

use link_grammar::LinkRelation;

use crate::ast::{Argument, Declaration, File, ItemConcept, ItemRule};
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, Move, Origin, Path, Rule, Slot, Trip, Walk,
};
use crate::scope::{self, SaveName, Scope, ScopeKind};
use crate::token::Ident;

/// What the declarations lowered so far have introduced.
pub(crate) struct Lowering<'s, R: LinkRelation> {
    /// The names of the rules and concepts.
    declared: BTreeSet<&'s str>,
    /// The walk of each concept, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concepts: BTreeMap<&'s str, Walk<R, Slot>>,
}

impl<'s, R: LinkRelation> Lowering<'s, R> {
    /// Nothing declared yet.
    pub(crate) fn new() -> Self {
        Self {
            declared: BTreeSet::new(),
            concepts: BTreeMap::new(),
        }
    }

    /// Adds a rule's or a concept's name, which no other declaration has.
    fn declare(&mut self, name: Ident<'s>) -> Result<(), SpannedError> {
        if !self.declared.insert(name.text) {
            let kind = ErrorKind::DuplicateName(name.text.to_owned());
            return Err(SpannedError::new(name.at, kind));
        }
        Ok(())
    }

    /// The rules of `file`. Each declaration sees the ones above it.
    pub(crate) fn file(
        mut self,
        file: File<'s, R>,
    ) -> Result<Vec<Rule<R>>, SpannedError> {
        let mut rules = Vec::new();
        for declaration in file.declarations {
            match declaration {
                Declaration::Concept(item) => self.concept(item)?,
                Declaration::Rule(item) => rules.push(self.rule(item)?),
            }
        }
        Ok(rules)
    }

    /// Keeps the walk of a concept, which has to save `words`.
    fn concept(
        &mut self,
        item: ItemConcept<'s, R>,
    ) -> Result<(), SpannedError> {
        self.declare(item.name)?;
        // `concept:noun(words)` would make the input and the output one
        // name.
        let parameter = item.parameter;
        if matches!(parameter.text, "words" | "quantity") {
            let kind = ErrorKind::DuplicateName(parameter.text.to_owned());
            return Err(SpannedError::new(parameter.at, kind));
        }
        let mut scope = Scope::concept(parameter.text);
        let body = item.body.lower(&mut scope)?;
        if !scope.saves_words() {
            let name = item.name.text.to_owned();
            let kind = ErrorKind::ConceptWithoutWords(name);
            return Err(SpannedError::new(item.name.at, kind));
        }
        self.concepts.insert(item.name.text, body);
        Ok(())
    }

    /// A rule with its own names. The relation's concepts run after the
    /// written walk.
    fn rule(
        &mut self,
        item: ItemRule<'s, R>,
    ) -> Result<Rule<R>, SpannedError> {
        self.declare(item.name)?;
        let mut scope = Scope::rule();
        let walk = item.walk.lower(&mut scope)?;
        let arguments = item
            .relation
            .arguments
            .into_iter()
            .map(|argument| self.argument(argument, &mut scope))
            .collect::<Result<_, _>>()?;
        Ok(Rule {
            anchor: item.anchor.0,
            walk,
            relation: item.relation.kind,
            arguments,
            slots: scope.slots(),
        })
    }

    /// A saved word as its own concept, or a call of a concept declared
    /// above from a saved word.
    fn argument(
        &self,
        argument: Argument<'s>,
        scope: &mut Scope<'s, scope::Rule>,
    ) -> Result<ConceptCall<R>, SpannedError> {
        match argument {
            Argument::Saved(name) => {
                scope.saved_slot(name).map(ConceptCall::saved)
            }
            Argument::Call { concept, word } => {
                self.concept_call(concept, word, scope)
            }
        }
    }

    /// A call of the concept named `concept`, declared above, from the
    /// word saved to `word`.
    fn concept_call(
        &self,
        concept: Ident<'s>,
        word: Ident<'s>,
        scope: &mut Scope<'s, scope::Rule>,
    ) -> Result<ConceptCall<R>, SpannedError> {
        let Some(body) = self.concepts.get(concept.text) else {
            let kind = ErrorKind::UnknownConcept(concept.text.to_owned());
            return Err(SpannedError::new(concept.at, kind));
        };
        let word = scope.saved_slot(word)?;
        Ok(scope.concept_call(body, word))
    }
}

/// A part of a walk that names saved words, lowered into one that numbers
/// them as slots in the scope `S`. The tree keeps its shape.
///
/// `@head:words` -> `@0:1`
pub(crate) trait Lower<S> {
    /// The same part with slots for names.
    type Lowered;

    /// The lowered part. Names are visited in the order they're written,
    /// and a name used before it is saved fails.
    fn lower(&self, scope: &mut S) -> Result<Self::Lowered, SpannedError>;
}

impl<S, T: Lower<S>> Lower<S> for [T] {
    type Lowered = Vec<T::Lowered>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Vec<T::Lowered>, SpannedError> {
        self.iter().map(|part| part.lower(scope)).collect()
    }
}

/// A walk's trips start at origins, which read names, so it lowers with a
/// whole scope.
impl<'s, K: ScopeKind<'s>, R: LinkRelation> Lower<Scope<'s, K>>
    for Walk<R, Ident<'s>>
{
    type Lowered = Walk<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s, K>,
    ) -> Result<Walk<R, Slot>, SpannedError> {
        self.trips.lower(scope).map(|trips| Walk { trips })
    }
}

impl<'s, K: ScopeKind<'s>, R: LinkRelation> Lower<Scope<'s, K>>
    for Trip<R, Ident<'s>>
{
    type Lowered = Trip<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s, K>,
    ) -> Result<Trip<R, Slot>, SpannedError> {
        Ok(Trip {
            origin: self.origin.lower(scope)?,
            path: self.path.lower(scope)?,
        })
    }
}

impl<'s, K: ScopeKind<'s>> Lower<Scope<'s, K>> for Origin<Ident<'s>> {
    type Lowered = Origin<Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s, K>,
    ) -> Result<Origin<Slot>, SpannedError> {
        match *self {
            Self::Anchor(end) => Ok(Origin::Anchor(end)),
            Self::Saved(name) => scope.saved_slot(name).map(Origin::Saved),
        }
    }
}

/// A path only saves names, so it lowers with any scope that saves.
impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Path<R, Ident<'s>>
{
    type Lowered = Path<R, Slot>;

    fn lower(&self, scope: &mut S) -> Result<Path<R, Slot>, SpannedError> {
        self.0.lower(scope).map(Path)
    }
}

/// The paths inside a choice or a repetition lower with the scope seen
/// from inside one.
impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Move<R, Ident<'s>>
{
    type Lowered = Move<R, Slot>;

    fn lower(&self, scope: &mut S) -> Result<Move<R, Slot>, SpannedError> {
        Ok(match self {
            Self::Step { link, end } => Move::Step {
                link: *link,
                end: *end,
            },
            Self::Save(name) => Move::Save(scope.save(*name)?),
            Self::Choice(alternatives) => {
                Move::Choice(alternatives.lower(&mut scope.nested())?)
            }
            Self::Repeat { path, quantifier } => Move::Repeat {
                path: path.lower(&mut scope.nested())?,
                quantifier: *quantifier,
            },
        })
    }
}
