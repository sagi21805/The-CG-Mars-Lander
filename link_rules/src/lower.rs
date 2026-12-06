//! Turns a parsed file into the checked HIR. [`Lower`] turns names into
//! slots, and each concept a relation calls is inlined into its rule.

use std::collections::{BTreeMap, BTreeSet};

use link_grammar::LinkRelation;

use crate::ast::{Argument, Declaration, File, ItemConcept, ItemRule};
use crate::error::{CompileError, ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, Move, Origin, Path, Quantifier, Rule, Slot, Trip, Walk,
};
use crate::parse::ParseStream;
use crate::scope::{Saved, Scope};
use crate::token::Ident;

/// The rules in `source`, in file order, with their concepts inlined.
pub(crate) fn lower<R: LinkRelation>(
    source: &str,
) -> Result<Vec<Rule<R>>, CompileError> {
    ParseStream::new(source)
        .parse()
        .and_then(|file| Lowering::new().file(file))
        .map_err(|error| CompileError::new(source, error))
}

/// What the declarations lowered so far have introduced.
struct Lowering<'s, R: LinkRelation> {
    /// The names of the rules and concepts.
    declared: BTreeSet<&'s str>,
    /// The walk of each concept, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concepts: BTreeMap<&'s str, Walk<R, Slot>>,
}

impl<'s, R: LinkRelation> Lowering<'s, R> {
    /// Nothing declared yet.
    fn new() -> Self {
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
    fn file(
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

    /// A call of a concept declared above, from a saved word.
    fn argument(
        &self,
        argument: Argument<'s>,
        scope: &mut Scope<'s>,
    ) -> Result<ConceptCall<R>, SpannedError> {
        let concept = argument.concept;
        let Some(body) = self.concepts.get(concept.text) else {
            let kind = ErrorKind::UnknownConcept(concept.text.to_owned());
            return Err(SpannedError::new(concept.at, kind));
        };
        let word = scope.saved_slot(argument.word)?;
        Ok(scope.call(body, word))
    }
}

/// A part of a walk that names saved words, lowered into one that numbers
/// them as slots. The tree keeps its shape.
///
/// `@head:words` -> `@0:1`
pub(crate) trait Lower<'s> {
    /// The same part with slots for names.
    type Lowered;

    /// The lowered part. Names are visited in the order they're written,
    /// and a name used before it is saved fails.
    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Self::Lowered, SpannedError>;
}

impl<'s, T: Lower<'s>> Lower<'s> for [T] {
    type Lowered = Vec<T::Lowered>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Vec<T::Lowered>, SpannedError> {
        self.iter().map(|part| part.lower(scope)).collect()
    }
}

impl<'s, R: LinkRelation> Lower<'s> for Walk<R, Ident<'s>> {
    type Lowered = Walk<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Walk<R, Slot>, SpannedError> {
        self.trips.lower(scope).map(|trips| Walk { trips })
    }
}

impl<'s, R: LinkRelation> Lower<'s> for Trip<R, Ident<'s>> {
    type Lowered = Trip<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Trip<R, Slot>, SpannedError> {
        Ok(Trip {
            origin: self.origin.lower(scope)?,
            path: self.path.lower(scope)?,
        })
    }
}

impl<'s> Lower<'s> for Origin<Ident<'s>> {
    type Lowered = Origin<Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Origin<Slot>, SpannedError> {
        match *self {
            Self::Anchor(end) => Ok(Origin::Anchor(end)),
            Self::Saved(name) => scope.saved_slot(name).map(Origin::Saved),
        }
    }
}

impl<'s, R: LinkRelation> Lower<'s> for Path<R, Ident<'s>> {
    type Lowered = Path<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Path<R, Slot>, SpannedError> {
        self.0.lower(scope).map(Path)
    }
}

impl<'s, R: LinkRelation> Lower<'s> for Move<R, Ident<'s>> {
    type Lowered = Move<R, Slot>;

    fn lower(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Move<R, Slot>, SpannedError> {
        Ok(match self {
            Self::Step { link, end } => Move::Step {
                link: *link,
                end: *end,
            },
            Self::Save(name) => Move::Save(scope.save(*name)?),
            Self::Choice(alternatives) => {
                Move::Choice(Self::lower_choice(alternatives, scope)?)
            }
            Self::Repeat { path, quantifier } => Move::Repeat {
                path: path.lower_repeated(*quantifier, scope)?,
                quantifier: *quantifier,
            },
        })
    }
}

impl<'s, R: LinkRelation> Path<R, Ident<'s>> {
    /// This path lowered as the body of a repetition. When `quantifier`
    /// allows no copies, what it saves doesn't count afterwards.
    fn lower_repeated(
        &self,
        quantifier: Quantifier,
        scope: &mut Scope<'s>,
    ) -> Result<Path<R, Slot>, SpannedError> {
        let before = scope.saved.clone();
        let path = self.lower(scope)?;
        if quantifier.min == 0 {
            scope.saved = before;
        }
        Ok(path)
    }
}

impl<'s, R: LinkRelation> Move<R, Ident<'s>> {
    /// `alternatives` lowered, each starting from what was saved before
    /// it. Afterwards, a name counts as saved only when every alternative
    /// saved it.
    fn lower_choice(
        alternatives: &[Path<R, Ident<'s>>],
        scope: &mut Scope<'s>,
    ) -> Result<Vec<Path<R, Slot>>, SpannedError> {
        let before = scope.saved.clone();
        let mut common: Option<Saved> = None;
        let mut lowered = Vec::new();
        for alternative in alternatives {
            scope.saved = before.clone();
            lowered.push(alternative.lower(scope)?);
            match &mut common {
                Some(common) => common.keep_common(&scope.saved),
                None => common = Some(scope.saved.clone()),
            }
        }
        scope.saved = common.expect("a choice has an alternative");
        Ok(lowered)
    }
}
