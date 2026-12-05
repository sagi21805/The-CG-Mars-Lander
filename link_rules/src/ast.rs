//! A rules file as written, and how each of its parts reads itself, in the
//! order of `rules/grammar.ebnf`. Declarations have their own types. A
//! walk is read straight into the [`Hir`], with names where the slots go.
//!
//! Parsing checks what one node can tell alone. [`lower`](crate::lower)
//! checks the rest.

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{End, Hir, Origin, Quantifier};
use crate::link_pattern::{LinkPattern, Matching, SUBSCRIPT_POSITIONS};
use crate::parse::{
    Braced, Bracketed, Parenthesized, Parse, ParseStream, Punctuated,
};
use crate::token::{Digits, Ident, UpperWord};

/// A walk as written, with names where the slots go.
pub(crate) type Walk<'s, R> = Hir<R, Ident<'s>>;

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
    pub body: Walk<'s, R>,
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
        let body = block(input)?;
        Ok(Some(ItemConcept {
            name,
            parameter,
            body,
        }))
    }
}

/// `name ":" "on" "(" links ")" branch { "|" branch } ";"`
pub(crate) struct ItemRule<'s, R: LinkRelation> {
    /// The rule's name.
    pub name: Ident<'s>,
    /// The patterns a starting link may match.
    pub anchor: Links<R>,
    /// The alternatives, in priority order.
    pub branches: Punctuated<Branch<'s, R>, Token![|]>,
}

/// A rule, if its name comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<ItemRule<'s, R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Some(name) = input.read() else {
            return Ok(None);
        };
        input.parse::<Token![:]>()?;
        input.parse::<Token![on]>()?;
        let Parenthesized(anchor) = input.parse()?;
        let branches = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Some(ItemRule {
            name,
            anchor,
            branches,
        }))
    }
}

/// `block "=>" relation`
pub(crate) struct Branch<'s, R: LinkRelation> {
    /// The written walk.
    pub path: Walk<'s, R>,
    /// What a successful walk builds.
    pub relation: RelationCall<'s>,
}

impl<'s, R: LinkRelation> Parse<'s> for Branch<'s, R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let path = block(input)?;
        input.parse::<Token![=>]>()?;
        let relation = input.parse()?;
        Ok(Self { path, relation })
    }
}

/// `"{" trip { "," trip } "}"`
fn block<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    let Braced(trips) = Braced::parse_with(input, |input| {
        Punctuated::<_, Token![,]>::parse_with(input, trip)
    })?;
    Ok(Hir::sequence(trips.into_iter().collect()))
}

/// `origin { postfix } [ "->" sequence ]`
fn trip<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    let origin = Hir::Origin(input.parse()?);
    let origin = postfixed(input, origin)?;
    if !input.eat::<Token![->]>() {
        return Ok(origin);
    }
    Ok(Hir::sequence(vec![origin, sequence(input)?]))
}

/// `"^" end | "@" name`
impl<'s> Parse<'s> for Origin<Ident<'s>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let at = input.next_at();
        if input.eat::<Token![^]>() {
            let end = input.parse()?;
            return Ok(Self::Anchor { end, at });
        }
        if input.eat::<Token![@]>() {
            return input.parse().map(Self::Saved);
        }
        Err(input.error(ErrorKind::Expected("`^` or `@`")))
    }
}

/// `sequence { "|" sequence }`
fn choice<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    let alternatives =
        Punctuated::<_, Token![|]>::parse_with(input, sequence)?;
    Ok(Hir::choice(alternatives.into_iter().collect()))
}

/// `item { "->" item }`
fn sequence<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    let items = Punctuated::<_, Token![->]>::parse_with(input, item)?;
    Ok(Hir::sequence(items.into_iter().collect()))
}

/// `atom { postfix }`
fn item<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    let atom = atom(input)?;
    postfixed(input, atom)
}

/// `links end | "(" choice ")"`. A list of links becomes a choice in list
/// order.
fn atom<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
) -> Result<Walk<'s, R>, SpannedError> {
    if let Some(Parenthesized(walk)) =
        Parenthesized::parse_optional_with(input, choice)?
    {
        return Ok(walk);
    }
    if let Some(Links(links)) = input.parse()? {
        let end = input.parse()?;
        let steps = links.into_iter().map(|link| Hir::Step { link, end });
        return Ok(Hir::choice(steps.collect()));
    }
    Err(input.error(ErrorKind::Expected("a step")))
}

/// `{ postfix }` applied to `walk` from left to right.
///
/// `x:a*` -> `(x:a)*`, `x*:a` -> `(x*):a`
fn postfixed<'s, R: LinkRelation>(
    input: &mut ParseStream<'s>,
    mut walk: Walk<'s, R>,
) -> Result<Walk<'s, R>, SpannedError> {
    loop {
        if input.eat::<Token![:]>() {
            walk = Hir::sequence(vec![walk, Hir::Save(input.parse()?)]);
            continue;
        }
        let Some(quantifier) = input.parse()? else {
            return Ok(walk);
        };
        walk = walk.repeated(quantifier);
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
        let brace_at = input.next_at();
        let Some(Braced(range)) =
            Braced::parse_optional_with(input, Quantifier::range)?
        else {
            return Ok(None);
        };
        if range.max.is_some_and(|max| max < range.min) {
            let kind = ErrorKind::EmptyRepetition;
            return Err(SpannedError::new(brace_at, kind));
        }
        Ok(Some(range))
    }
}

impl Quantifier {
    /// The inside of a range, `number [ "," [ number ] ]`.
    ///
    /// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
    fn range(input: &mut ParseStream<'_>) -> Result<Self, SpannedError> {
        let min = input.parse::<Digits>()?.number()?;
        let max = if input.eat::<Token![,]>() {
            input.read::<Digits>().map(Digits::number).transpose()?
        } else {
            Some(min)
        };
        Ok(Self { min, max })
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
impl<'s> Parse<'s> for End {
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

/// `link | "[" link { "|" link } "]"`, in list order.
pub(crate) struct Links<R: LinkRelation>(pub Vec<LinkPattern<R>>);

impl<'s, R: LinkRelation> Parse<'s> for Links<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input
            .parse::<Option<Self>>()?
            .ok_or_else(|| input.error(ErrorKind::Expected("a link")))
    }
}

/// Links, if a `[` or a link comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<Links<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let list: Option<Bracketed<Punctuated<_, Token![|]>>> =
            input.parse()?;
        if let Some(Bracketed(links)) = list {
            return Ok(Some(Links(links.into_iter().collect())));
        }
        let link = input.parse::<Option<LinkPattern<R>>>()?;
        Ok(link.map(|link| Links(vec![link])))
    }
}

impl<'s, R: LinkRelation> Parse<'s> for LinkPattern<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Self::from_word(input.parse()?)
    }
}

/// A link, if one comes next.
impl<'s, R: LinkRelation> Parse<'s> for Option<LinkPattern<R>> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.read().map(LinkPattern::from_word).transpose()
    }
}

impl<R: LinkRelation> LinkPattern<R> {
    /// The pattern that one link label writes.
    ///
    /// `MVp -> at least MVp`, `PP! -> exactly PP`
    fn from_word(word: UpperWord<'_>) -> Result<Self, SpannedError> {
        let error = |kind| SpannedError::new(word.at, kind);
        let (label, matching) = match word.text.strip_suffix('!') {
            Some(label) => (label, Matching::Exact),
            None => (word.text, Matching::AtLeast),
        };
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
        Ok(Self::new(relation, subscript, matching))
    }
}

/// `relation_name "(" argument { "," argument } ")"`
pub(crate) struct RelationCall<'s> {
    /// Which relation.
    pub kind: RelationKind,
    /// One concept for each of its fields, in order.
    pub arguments: Punctuated<Argument<'s>, Token![,]>,
}

impl<'s> Parse<'s> for RelationCall<'s> {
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
        Ok(Self { kind, arguments })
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
