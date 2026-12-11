//! Turns a parsed file into the checked HIR. [`Lower`] turns names into
//! slots, and each concept a relation calls is inlined into its rule.

use std::collections::{BTreeMap, BTreeSet};

use link_grammar::LinkRelation;

use crate::ast::{Argument, Declaration, File, ItemConcept, ItemRule};
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    Choice, ConceptCall, ConceptName, Move, Origin, Path, Repeat, Rule,
    Trip, Walk,
};
use crate::scope::{ConceptScope, ReadName, RuleScope, SaveName, Scope};
use crate::token::Ident;

/// What the declarations lowered so far have introduced.
pub(crate) struct Lowering<'s, R: LinkRelation> {
    /// The names of the rules and concepts.
    declared: BTreeSet<&'s str>,
    /// The walk of each concept, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concepts: BTreeMap<&'s str, Walk<R, ConceptName>>,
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
        let mut scope = ConceptScope::new(item.parameter)?;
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
        let mut scope = RuleScope::new();
        let walk = item.walk.lower(&mut scope)?;
        let relation = item
            .relation
            .try_map(|argument| self.argument(argument, &mut scope))?;
        Ok(Rule {
            anchor: item.anchor,
            walk,
            relation,
            slots: scope.slots(),
        })
    }

    /// A call of a concept declared above, from a saved word.
    fn argument(
        &self,
        argument: Argument<'s>,
        scope: &mut RuleScope<'s>,
    ) -> Result<ConceptCall<R>, SpannedError> {
        let concept = argument.concept;
        let Some(body) = self.concepts.get(concept.text) else {
            let kind = ErrorKind::UnknownConcept(concept.text.to_owned());
            return Err(SpannedError::new(concept.at, kind));
        };
        let word = scope.saved_name(argument.word)?;
        Ok(scope.concept_call(body, word))
    }
}

/// A part of a walk that names saved words, lowered into one that refers
/// to them as the scope `S` does, by slot in a rule and by
/// [`ConceptName`] in a concept. The tree keeps its shape.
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
impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Walk<R, Ident<'s>> {
    type Lowered = Walk<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Walk<R, S::Name>, SpannedError> {
        self.trips.lower(scope).map(|trips| Walk { trips })
    }
}

impl<'s, S: Scope<'s>, R: LinkRelation> Lower<S> for Trip<R, Ident<'s>> {
    type Lowered = Trip<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Trip<R, S::Name>, SpannedError> {
        Ok(Trip {
            origin: self.origin.lower(scope)?,
            path: self.path.lower(scope)?,
        })
    }
}

impl<'s, S: Scope<'s>> Lower<S> for Origin<Ident<'s>> {
    type Lowered = Origin<S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Origin<S::Name>, SpannedError> {
        match *self {
            Self::Anchor(end) => Ok(Origin::Anchor(end)),
            Self::Saved(name) => scope.saved_name(name).map(Origin::Saved),
        }
    }
}

/// A path only saves names, so it lowers with any scope that saves.
impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Path<R, Ident<'s>>
{
    type Lowered = Path<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Path<R, S::Name>, SpannedError> {
        self.0.lower(scope).map(Path)
    }
}

impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Move<R, Ident<'s>>
{
    type Lowered = Move<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Move<R, S::Name>, SpannedError> {
        Ok(match self {
            Self::Step(step) => Move::Step(step.clone()),
            Self::Save(name) => Move::Save(scope.save(*name)?),
            Self::Choice(choice) => Move::Choice(choice.lower(scope)?),
            Self::Repeat(repeat) => Move::Repeat(repeat.lower(scope)?),
        })
    }
}

/// The alternatives lower with the scope seen from inside a choice.
impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Choice<R, Ident<'s>>
{
    type Lowered = Choice<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Choice<R, S::Name>, SpannedError> {
        self.0.lower(&mut scope.nested()).map(Choice)
    }
}

/// The path lowers with the scope seen from inside a repetition.
impl<'s, S: SaveName<'s>, R: LinkRelation> Lower<S>
    for Repeat<R, Ident<'s>>
{
    type Lowered = Repeat<R, S::Name>;

    fn lower(
        &self,
        scope: &mut S,
    ) -> Result<Repeat<R, S::Name>, SpannedError> {
        Ok(Repeat {
            path: self.path.lower(&mut scope.nested())?,
            quantifier: self.quantifier,
        })
    }
}
