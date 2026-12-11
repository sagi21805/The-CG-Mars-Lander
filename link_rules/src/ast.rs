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
    Choice, LinkEnd, More, Move, Origin, Path, Quantifier, Repeat, Step,
    Trip, Walk,
};
use crate::link_pattern::{
    LinkPattern, Links, Matching, SUBSCRIPT_POSITIONS, TypedLinkPattern,
};
use crate::parse::{
    Braced, Bracketed, Parenthesized, Parse, ParseStream, Punctuated,
};
use crate::token::{Digits, Ident, UpperWord};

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
        let walk = block::<_, Origin<_>>(input)?;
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

/// `origin { ":" name } [ "->" sequence ]`, starting at an `O`.
fn trip<'s, R: LinkRelation, O: Parse<'s> + Into<Origin<Ident<'s>>>>(
    input: &mut ParseStream<'s>,
) -> Result<Trip<R, Ident<'s>>, SpannedError> {
    let origin = input.parse::<O>()?.into();
    let mut path = Path(Vec::new());
    while input.eat::<Token![:]>() {
        path.0.push(Move::Save(input.parse()?));
    }
    if input.eat::<Token![->]>() {
        path.0.extend(sequence(input)?);
    }
    Ok(Trip { origin, path })
}

/// `"^" end | "@" name`
impl<'s> Parse<'s> for Origin<Ident<'s>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![^]>() {
            return input.parse().map(Self::Anchor);
        }
        if input.eat::<Token![@]>() {
            return input.parse().map(Self::Saved);
        }
        Err(input.error(ErrorKind::Expected("`^` or `@`")))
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

/// `sequence { "|" sequence }`. One sequence is its own path, as `(a)`
/// is `a`, so a [`Choice`] always has two or more.
fn choice<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    let alternatives: Vec<_> =
        Punctuated::<_, Token![|]>::parse_with(input, sequence)?
            .into_iter()
            .collect();
    Ok(match <[_; 1]>::try_from(alternatives) {
        Ok([sequence]) => sequence,
        Err(alternatives) => {
            Path(vec![Move::Choice(Choice(alternatives))])
        }
    })
}

/// `item { "->" item }`
fn sequence<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    Punctuated::<_, Token![->]>::parse_with(input, item)
        .map(|items| items.into_iter().flatten().collect())
}

/// `atom { postfix }`
fn item<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    atom(input)?.with_suffixes(input)
}

/// `step | group`, where a group is `"(" choice ")"`.
fn atom<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Path<R, Ident<'s>>, SpannedError> {
    if let Some(step) = input.parse()? {
        return Ok(Path(vec![Move::Step(step)]));
    }
    if let Some(Parenthesized(path)) =
        Parenthesized::parse_optional_with(input, choice)?
    {
        return Ok(path);
    }
    Err(input.error(ErrorKind::Expected("`[` or `(`")))
}

/// `links end`, if a `[` comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Step<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Some(links) = input.parse()? else {
            return Ok(None);
        };
        let end = input.parse()?;
        Ok(Some(Step { links, end }))
    }
}

impl<'s, R: LinkRelation> Path<R, Ident<'s>> {
    /// This path with the suffixes that follow it (`:name`, `?`, `*`, `+`,
    /// `{n,m}`), applied left to right.
    ///
    /// `x:a*` -> `(x:a)*`, `x*:a` -> `(x*):a`
    fn with_suffixes(
        mut self,
        input: &mut ParseStream<'s>,
    ) -> Result<Self, SpannedError> {
        loop {
            if input.eat::<Token![:]>() {
                self.0.push(Move::Save(input.parse()?));
            } else if let Some(quantifier) = input.parse()? {
                self = Path(vec![Move::Repeat(Repeat {
                    path: self,
                    quantifier,
                })]);
            } else {
                return Ok(self);
            }
        }
    }
}

/// `"?" | "*" | "+" | range`, if one comes next.
impl<'s> Parse<'s> for Option<Quantifier> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![?]>() {
            return Ok(Some(Quantifier::at_most(1)));
        }
        if input.eat::<Token![*]>() {
            return Ok(Some(Quantifier::at_least(0)));
        }
        if input.eat::<Token![+]>() {
            return Ok(Some(Quantifier::at_least(1)));
        }
        let range = Braced::parse_optional_with(input, Quantifier::range)?;
        Ok(range.map(|Braced(range)| range))
    }
}

impl Quantifier {
    /// The inside of a range, `number [ "," [ number ] ]`.
    ///
    /// `{2} -> 2, up to 0 more`, `{2,} -> 2 or more`,
    /// `{1,3} -> 1, up to 2 more`
    fn range(input: &mut ParseStream<'_>) -> Result<Self, SpannedError> {
        let min = input.parse::<Digits>()?.number()?;
        if !input.eat::<Token![,]>() {
            return Ok(Self {
                min,
                more: More::UpTo(0),
            });
        }
        let Some(max) = input.read::<Digits>() else {
            return Ok(Self::at_least(min));
        };
        let more = max.number()?.checked_sub(min).ok_or_else(|| {
            SpannedError::new(max.at, ErrorKind::EmptyRepetition)
        })?;
        Ok(Self {
            min,
            more: More::UpTo(more),
        })
    }
}

impl Digits<'_> {
    /// The digits' value, which fits in 32 bits.
    fn number(self) -> Result<u32, SpannedError> {
        self.text.parse().map_err(|_| {
            SpannedError::new(self.at, ErrorKind::NumberTooLarge)
        })
    }
}

/// `".L" | ".R"`
impl<'s> Parse<'s> for LinkEnd {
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
