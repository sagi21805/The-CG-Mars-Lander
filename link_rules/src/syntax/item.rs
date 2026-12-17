//! The declarations of a rules file, and the relation a rule builds, each
//! of which reads itself.

use conceptual_graphs::{ConceptualRelation, RelationKind};
use link_grammar::LinkRelation;

use super::stream::{Parenthesized, Parse, ParseStream, Punctuated};
use super::token::{Ident, UpperWord};
use super::walk::{AnchorOrigin, SavedOrigin, block};
use crate::error::{ErrorKind, SpannedError};
use crate::hir::Walk;
use crate::link_pattern::Links;

/// `{ concept | rule }`
pub(crate) struct File<'s, R: LinkRelation> {
    /// The declarations, in file order.
    pub declarations: Vec<Declaration<'s, R>>,
}

impl<'s, R: LinkRelation> Parse<'s> for File<'s, R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let mut declarations = Vec::new();
        while !input.is_empty() {
            declarations.push(input.parse()?);
        }
        Ok(Self { declarations })
    }
}

/// `concept | rule`
pub(crate) enum Declaration<'s, R: LinkRelation> {
    /// A walk that rules call.
    Concept(ItemConcept<'s, R>),
    /// A walk from a link to a relation.
    Rule(ItemRule<'s, R>),
}

impl<'s, R: LinkRelation> Parse<'s> for Declaration<'s, R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if let Some(concept) = input.parse()? {
            return Ok(Self::Concept(concept));
        }
        if let Some(rule) = input.parse()? {
            return Ok(Self::Rule(rule));
        }
        Err(input.error(ErrorKind::Expected("a declaration")))
    }
}

/// `"concept" ":" name "(" name ")" block`
pub(crate) struct ItemConcept<'s, R: LinkRelation> {
    /// What rules call it by.
    pub name: Ident<'s>,
    /// The name of the word the caller passes.
    pub parameter: Ident<'s>,
    /// Its walk.
    pub body: Walk<R, Ident<'s>>,
}

/// A concept, if `concept` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<ItemConcept<'s, R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if !input.eat::<Token![concept]>() {
            return Ok(None);
        }
        input.parse::<Token![:]>()?;
        let name = input.parse()?;
        let Parenthesized(parameter) = input.parse()?;
        let body = block::<_, SavedOrigin>(input)?;
        Ok(Some(ItemConcept {
            name,
            parameter,
            body,
        }))
    }
}

/// `name "(" links ")" block "=>" relation ";"`
pub(crate) struct ItemRule<'s, R: LinkRelation> {
    /// The rule's name.
    pub name: Ident<'s>,
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The written walk.
    pub walk: Walk<R, Ident<'s>>,
    /// What a successful walk builds, with the concept of each field.
    pub relation: ConceptualRelation<Argument<'s>>,
}

/// A rule, if its name comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<ItemRule<'s, R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Some(name) = input.read() else {
            return Ok(None);
        };
        let Parenthesized(anchor) = input.parse()?;
        let walk = block::<_, AnchorOrigin>(input)?;
        input.parse::<Token![=>]>()?;
        let relation = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Some(ItemRule {
            name,
            anchor,
            walk,
            relation,
        }))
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
        let Parenthesized(arguments): Parenthesized<
            Punctuated<_, Token![,]>,
        > = input.parse()?;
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
pub(crate) struct Argument<'s> {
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
