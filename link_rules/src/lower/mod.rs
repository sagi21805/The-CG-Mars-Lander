//! Turns a parsed file into the checked HIR. [`Lower`] turns a rule's
//! saves into the calls the relation makes on each name, and a concept's
//! into its outputs. A call names its concept by index.

mod concept_scope;
mod rule_scope;
mod scope;
mod walk;

use std::collections::{BTreeMap, BTreeSet};

use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    CallId, CheckedFile, ConceptCall, ConceptIndex, ConceptOrigin,
    ConceptOutput, Rule, Walk,
};
use crate::syntax::{
    Argument, Declaration, File, Ident, ItemConcept, ItemRule,
};
use concept_scope::ConceptScope;
use rule_scope::{FieldCall, RuleScope};
use walk::Lower;

/// What the declarations lowered so far have introduced.
pub(crate) struct Lowering<'s, R: LinkRelation> {
    /// The names of the rules and concepts.
    declared: BTreeSet<&'s str>,
    /// Each concept's index, by name, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concept_names: BTreeMap<&'s str, ConceptIndex>,
    /// Each concept's walk, by index.
    concepts: Vec<Walk<R, ConceptOrigin, ConceptOutput>>,
}

impl<'s, R: LinkRelation> Lowering<'s, R> {
    /// Nothing declared yet.
    pub(crate) fn new() -> Self {
        Self {
            declared: BTreeSet::new(),
            concept_names: BTreeMap::new(),
            concepts: Vec::new(),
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

    /// The concepts and rules of `file`. Each declaration sees the ones
    /// above it.
    pub(crate) fn file(
        mut self,
        file: File<'s, R>,
    ) -> Result<CheckedFile<R>, SpannedError> {
        let mut rules = Vec::new();
        for declaration in file.declarations {
            match declaration {
                Declaration::Concept(item) => self.concept(item)?,
                Declaration::Rule(item) => rules.push(self.rule(item)?),
            }
        }
        Ok(CheckedFile {
            concepts: self.concepts,
            rules,
        })
    }

    /// Keeps the walk of a concept, which has to save `words`.
    fn concept(
        &mut self,
        item: ItemConcept<'s, R>,
    ) -> Result<(), SpannedError> {
        self.declare(item.name)?;
        let mut scope = ConceptScope::new();
        let body = item.body.lower(&mut scope)?;
        if !scope.saves_words() {
            let name = item.name.text.to_owned();
            let kind = ErrorKind::ConceptWithoutWords(name);
            return Err(SpannedError::new(item.name.at, kind));
        }
        let index = ConceptIndex::new(self.concepts.len());
        self.concept_names.insert(item.name.text, index);
        self.concepts.push(body);
        Ok(())
    }

    /// A rule with its own names. The relation is read first, so each
    /// save knows the calls it makes.
    fn rule(
        &mut self,
        item: ItemRule<'s, R>,
    ) -> Result<Rule<R>, SpannedError> {
        self.declare(item.name)?;
        let mut ids = (0..).map(CallId::new);
        let reads = item.relation.try_map(|argument| {
            let id = ids.next().expect("a relation joins few concepts");
            self.argument(argument, id)
        })?;
        let mut scope = RuleScope::new(&reads);
        let walk = item.walk.lower(&mut scope)?;
        scope.check_saved()?;
        Ok(Rule {
            anchor: item.anchor,
            walk,
            output: reads.map(|read| read.call.id),
        })
    }

    /// A call of a concept declared above, as field `id`.
    fn argument(
        &self,
        argument: Argument<'s>,
        id: CallId,
    ) -> Result<FieldCall<'s>, SpannedError> {
        let name = argument.concept;
        let Some(&concept) = self.concept_names.get(name.text) else {
            let kind = ErrorKind::UnknownConcept(name.text.to_owned());
            return Err(SpannedError::new(name.at, kind));
        };
        Ok(FieldCall {
            word: argument.word,
            call: ConceptCall { concept, id },
        })
    }
}
