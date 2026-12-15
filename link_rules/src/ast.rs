//! A rules file as written, and how each of its parts reads itself, in the
//! order of `rules/grammar.ebnf`. Declarations have their own types. A
//! walk is read straight into the HIR's [`Walk`], with names where the
//! slots go.
//!
//! Parsing checks what one node can tell alone. [`lower`](crate::lower)
//! checks the rest.

use conceptual_graphs::{ConceptualRelation, RelationKind};
use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    LinkSide, Move, Origin, Path, Quantifier, Repeat, Step, Trip, Walk,
};
use crate::link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS, TypedLinkPattern,
};
use crate::parse::{
    Braced, Bracketed, Parenthesized, Parse, ParseStream, Punctuated,
};
use crate::token::{Ident, UpperWord};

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

/// `"{" trip { "," trip } "}"`, whose trips start at an `O`.
fn block<'s, R: LinkRelation, O: Parse<'s> + Into<Origin<Ident<'s>>>>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<R, Ident<'s>>, SpannedError> {
    let Braced(trips) = Braced::parse_with(input, |input| {
        Punctuated::<_, Token![,]>::parse_with(input, trip::<R, O>)
    })?;
    Ok(Walk {
        trips: trips.into_iter().collect(),
    })
}

/// `origin [ ":" name ] [ "->" sequence ]`, starting at an `O`.
fn trip<'s, R: LinkRelation, O: Parse<'s> + Into<Origin<Ident<'s>>>>(
    input: &mut ParseStream<'s>,
) -> Result<Trip<R, Ident<'s>>, SpannedError> {
    let origin = input.parse::<O>()?.into();
    let mut path = Path(Vec::new());
    if input.eat::<Token![:]>() {
        path.0.push(Move::Save(input.parse()?));
    }
    if input.eat::<Token![->]>() {
        path.0.extend(sequence(input)?);
    }
    Ok(Trip { origin, path })
}

/// `"^" side`, the only origin a rule has, because it reads saved words
/// only through the concepts its relation calls.
struct AnchorOrigin(LinkSide);

impl<'s> Parse<'s> for AnchorOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![^]>()?;
        input.parse().map(Self)
    }
}

impl From<AnchorOrigin> for Origin<Ident<'_>> {
    fn from(AnchorOrigin(side): AnchorOrigin) -> Self {
        Self::Anchor(side)
    }
}

/// `"@" name`, the only origin a concept has, because it has no starting
/// link.
struct SavedOrigin<'s>(Ident<'s>);

impl<'s> Parse<'s> for SavedOrigin<'s> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.peek::<Token![^]>() {
            return Err(input.error(ErrorKind::AnchorInConcept));
        }
        input.parse::<Token![@]>()?;
        input.parse().map(Self)
    }
}

impl<'s> From<SavedOrigin<'s>> for Origin<Ident<'s>> {
    fn from(SavedOrigin(name): SavedOrigin<'s>) -> Self {
        Self::Saved(name)
    }
}

/// `item { "->" item }`
fn sequence<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    Punctuated::<_, Token![->]>::parse_with(input, item)
        .map(|items| items.into_iter().flatten().collect())
}

/// `atom [ ":" name ] [ quantifier ]`
fn item<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    atom(input)?.with_postfixes(input)
}

/// `step | group`, where a group is `"(" sequence ")"`. A group is its
/// own path, as `(a)` is `a`.
fn atom<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    if let Some(step) = input.parse()? {
        return Ok(Path(vec![Move::Step(step)]));
    }
    if let Some(Parenthesized(path)) =
        Parenthesized::parse_optional_with(input, sequence)?
    {
        return Ok(path);
    }
    Err(input.error(ErrorKind::Expected("`[` or `(`")))
}

/// `links side`, if a `[` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Step<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Some(links) = input.parse()? else {
            return Ok(None);
        };
        let side = input.parse()?;
        Ok(Some(Step { links, side }))
    }
}

impl<'s, R: LinkRelation> Path<R, Ident<'s>> {
    /// This path with the save and the quantifier that may follow it.
    /// The quantifier repeats the save too.
    ///
    /// `x:a*` -> `(x:a)*`
    fn with_postfixes(
        mut self,
        input: &mut ParseStream<'s>,
    ) -> Result<Self, SpannedError> {
        if input.eat::<Token![:]>() {
            self.0.push(Move::Save(input.parse()?));
        }
        let at = input.next_at();
        let Some(quantifier) = input.parse::<Option<Quantifier>>()? else {
            return Ok(self);
        };
        if quantifier.loops() {
            if self.may_stay() {
                return Err(SpannedError::new(
                    at,
                    ErrorKind::RepeatWithoutStep,
                ));
            }
            if self.steps_to(LinkSide::Left)
                && self.steps_to(LinkSide::Right)
            {
                return Err(SpannedError::new(
                    at,
                    ErrorKind::RepeatBothSides,
                ));
            }
        }
        Ok(Path(vec![Move::Repeat(Repeat {
            path: self,
            quantifier,
        })]))
    }
}

/// `"?" | "*" | "+"`, if one comes next.
impl<'s> Parse<'s> for Option<Quantifier> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![?]>() {
            return Ok(Some(Quantifier::Optional));
        }
        if input.eat::<Token![*]>() {
            return Ok(Some(Quantifier::Star));
        }
        if input.eat::<Token![+]>() {
            return Ok(Some(Quantifier::Plus));
        }
        Ok(None)
    }
}

/// `".L" | ".R"`
impl<'s> Parse<'s> for LinkSide {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![.L]>() {
            return Ok(Self::Left);
        }
        if input.eat::<Token![.R]>() {
            return Ok(Self::Right);
        }
        Err(input.error(ErrorKind::Expected("`.L` or `.R`")))
    }
}

/// `"[" link { "|" link } "]"`, in list order.
impl<'s, R: LinkRelation> Parse<'s> for Links<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Bracketed(links): Bracketed<Punctuated<_, Token![|]>> =
            input.parse()?;
        Ok(Self(links.into_iter().collect()))
    }
}

/// Links, if a `[` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Links<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let list: Option<Bracketed<Punctuated<_, Token![|]>>> =
            input.parse()?;
        Ok(
            list.map(|Bracketed(links)| {
                Links(links.into_iter().collect())
            }),
        )
    }
}

impl<'s, R: LinkRelation> Parse<'s> for LinkPattern<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Self::from_word(input.parse()?)
    }
}

impl<R: LinkRelation> LinkPattern<R> {
    /// The pattern that one link label writes. A `!` makes it exact.
    ///
    /// `MVp -> AtLeast(MVp)`, `PP! -> Exact(PP)`
    fn from_word(word: UpperWord<'_>) -> Result<Self, SpannedError> {
        match word.text.strip_suffix('!') {
            Some(label) => TypedLinkPattern::from_label(label, word.at)
                .map(Self::Exact),
            None => TypedLinkPattern::from_label(word.text, word.at)
                .map(Self::AtLeast),
        }
    }
}

impl<M: Matching, R: LinkRelation> TypedLinkPattern<M, R> {
    /// The pattern of a label without its `!`, such as `MVp`, which starts
    /// at the byte `at`.
    fn from_label(label: &str, at: usize) -> Result<Self, SpannedError> {
        let error = |kind| SpannedError::new(at, kind);
        let subscript =
            label.trim_start_matches(|c: char| c.is_ascii_uppercase());
        let code = &label[..label.len() - subscript.len()];
        if subscript.contains(|c: char| c.is_ascii_uppercase()) {
            return Err(error(ErrorKind::Expected("a link")));
        }
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(error(ErrorKind::SubscriptTooLong));
        }
        let relation = R::from_code(code).ok_or_else(|| {
            error(ErrorKind::UnknownLink(code.to_owned()))
        })?;
        Ok(Self::new(relation, subscript))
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
