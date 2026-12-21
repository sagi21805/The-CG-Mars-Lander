//! The declarations of a rules file, read straight into the checked
//! file, and the relation a rule builds. Each declaration sees the
//! concepts above it.

use std::collections::{BTreeMap, BTreeSet};

use conceptual_graphs::{ConceptualRelation, RelationKind};
use link_grammar::LinkRelation;

use super::scope::{ConceptScope, RuleScope};
use super::stream::{Parenthesized, Parse, ParseStream};
use super::token::{Ident, UpperWord};
use super::walk::block;
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    ConceptCall, ConceptIndex, ConceptOrigin, ConceptOutput, File, Rule,
    RuleIndex, Walk,
};

/// `{ concept | rule }`
impl<'s, R: LinkRelation> Parse<'s> for File<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let mut declarations = Declarations::new();
        let mut rules = Vec::new();
        while !input.is_empty() {
            if input.eat::<Token![concept]>() {
                declarations.concept(input)?;
            } else {
                rules.push(declarations.rule(input)?);
            }
        }
        Ok(Self {
            concepts: declarations.concepts,
            rules,
        })
    }
}

/// What the declarations read so far have introduced.
struct Declarations<'s, R: LinkRelation> {
    /// The names of the rules and concepts.
    declared: BTreeSet<&'s str>,
    /// Each concept's index, by name, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concept_names: BTreeMap<&'s str, ConceptIndex>,
    /// Each rule's index, by name, for the rules below to give way to.
    rule_names: BTreeMap<&'s str, RuleIndex>,
    /// Each concept's walk, by index.
    concepts: Vec<Walk<R, ConceptOrigin, ConceptOutput>>,
}

impl<'s, R: LinkRelation> Declarations<'s, R> {
    /// Nothing declared yet.
    fn new() -> Self {
        Self {
            declared: BTreeSet::new(),
            concept_names: BTreeMap::new(),
            rule_names: BTreeMap::new(),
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

    /// The index of `name`, a concept declared above.
    fn concept_index(
        &self,
        name: Ident<'s>,
    ) -> Result<ConceptIndex, SpannedError> {
        self.concept_names.get(name.text).copied().ok_or_else(|| {
            let kind = ErrorKind::UnknownConcept(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }

    /// The index of `name`, a rule declared above.
    fn rule_index(
        &self,
        name: Ident<'s>,
    ) -> Result<RuleIndex, SpannedError> {
        self.rule_names.get(name.text).copied().ok_or_else(|| {
            let kind = ErrorKind::UnknownRule(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }

    /// `":" name block`, after `concept`. Keeps the walk of a concept,
    /// which has to save `words`.
    fn concept(
        &mut self,
        input: &mut ParseStream<'s>,
    ) -> Result<(), SpannedError> {
        input.parse::<Token![:]>()?;
        let name: Ident = input.parse()?;
        self.declare(name)?;
        let mut scope = ConceptScope::new();
        let walk = block(input, &mut scope)?;
        if !scope.saves_words() {
            let kind =
                ErrorKind::ConceptWithoutWords(name.text.to_owned());
            return Err(SpannedError::new(name.at, kind));
        }
        let index = ConceptIndex::new(self.concepts.len());
        self.concept_names.insert(name.text, index);
        self.concepts.push(walk);
        Ok(())
    }

    /// `name "(" links ")" [ "unless" name { "," name } ] block "=>"
    /// relation ";"`. The relation comes after the walk, so it finds the
    /// slot of each name it reads.
    fn rule(
        &mut self,
        input: &mut ParseStream<'s>,
    ) -> Result<Rule<R>, SpannedError> {
        let name = input.read().ok_or_else(|| {
            input.error(ErrorKind::Expected("a declaration"))
        })?;
        self.declare(name)?;
        let Parenthesized(anchor) = input.parse()?;
        let unless = if input.eat::<Token![unless]>() {
            input.separated::<Token![,], _>(|input| {
                self.rule_index(input.parse()?)
            })?
        } else {
            Vec::new()
        };
        let mut scope = RuleScope::new();
        let walk = block(input, &mut scope)?;
        input.parse::<Token![=>]>()?;
        let relation: ConceptualRelation<Argument> = input.parse()?;
        input.parse::<Token![;]>()?;
        let output = relation.try_map(|argument| {
            Ok(ConceptCall {
                concept: self.concept_index(argument.concept)?,
                slot: scope.slot(argument.word)?,
            })
        })?;
        // Added last, so a rule can't give way to itself. Every rule that
        // parses is kept, so the count is the rule's index in the file.
        let index = RuleIndex::new(self.rule_names.len());
        self.rule_names.insert(name.text, index);
        Ok(Rule {
            anchor,
            unless,
            walk,
            output,
            slots: scope.len(),
        })
    }
}

/// `relation_name "(" argument { "," argument } ")"`, with one argument
/// for each of the relation's fields.
impl<'s> Parse<'s> for ConceptualRelation<Argument<'s>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let name: UpperWord = input.read().ok_or_else(|| {
            input.error(ErrorKind::Expected("a relation name"))
        })?;
        let kind =
            RelationKind::from_name(name.text).ok_or_else(|| {
                SpannedError::new(
                    name.at,
                    ErrorKind::UnknownRelation(name.text.to_owned()),
                )
            })?;
        let Parenthesized(arguments) =
            Parenthesized::parse_with(input, |input| {
                input.separated::<Token![,], _>(Argument::parse)
            })?;
        if arguments.len() != kind.arity() {
            return Err(SpannedError::new(
                name.at,
                ErrorKind::ArgumentCount {
                    relation: name.text.to_owned(),
                    expected: kind.arity(),
                },
            ));
        }
        Ok(kind.join(arguments))
    }
}

/// `name "(" name ")"`, a call of a concept from a saved word.
struct Argument<'s> {
    /// The concept.
    pub concept: Ident<'s>,
    /// The saved name it starts from.
    pub word: Ident<'s>,
}

impl<'s> Parse<'s> for Argument<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let concept = input.parse()?;
        let Parenthesized(word) = input.parse()?;
        Ok(Self { concept, word })
    }
}
