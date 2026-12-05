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
use crate::token::{
    Digits, Ident, OpenBrace, OpenBracket, OpenParen, UpperWord,
};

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
        if input.peek::<Token![concept]>() {
            return input.parse().map(Self::Concept);
        }
        if input.peek::<Ident>() {
            return input.parse().map(Self::Rule);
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

impl<'s, R: LinkRelation> Parse<'s> for ItemConcept<'s, R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![concept]>()?;
        input.parse::<Token![:]>()?;
        let name = input.parse()?;
        let Parenthesized(parameter) = input.parse()?;
        let body = block(input)?;
        Ok(Self {
            name,
            parameter,
            body,
        })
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

impl<'s, R: LinkRelation> Parse<'s> for ItemRule<'s, R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let name = input.parse()?;
        input.parse::<Token![:]>()?;
        input.parse::<Token![on]>()?;
        let Parenthesized(anchor) = input.parse()?;
        let branches = input.parse()?;
        input.parse::<Token![;]>()?;
        Ok(Self {
            name,
            anchor,
            branches,
        })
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
    if input.peek::<OpenParen>() {
        let Parenthesized(walk) =
            Parenthesized::parse_with(input, choice)?;
        return Ok(walk);
    }
    if !input.peek::<OpenBracket>() && !input.peek::<UpperWord>() {
        return Err(input.error(ErrorKind::Expected("a step")));
    }
    let Links(links) = input.parse()?;
    let end = input.parse()?;
    let steps = links
        .into_iter()
        .map(|link| Hir::Step { link, end })
        .collect();
    Ok(Hir::choice(steps))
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
        if input.peek::<OpenBrace>() {
            return input.parse().map(Some);
        }
        let (min, max) = if input.eat::<Token![?]>() {
            (0, Some(1))
        } else if input.eat::<Token![*]>() {
            (0, None)
        } else if input.eat::<Token![+]>() {
            (1, None)
        } else {
            return Ok(None);
        };
        Ok(Some(Quantifier { min, max }))
    }
}

/// The range `"{" number [ "," [ number ] ] "}"`.
///
/// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
impl<'s> Parse<'s> for Quantifier {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let brace_at = input.next_at();
        let Braced((min, max)) = Braced::parse_with(input, bounds)?;
        if max.is_some_and(|max| max < min) {
            let kind = ErrorKind::EmptyRepetition;
            return Err(SpannedError::new(brace_at, kind));
        }
        Ok(Self { min, max })
    }
}

/// `number [ "," [ number ] ]`, as a range's fewest and most repetitions.
fn bounds(
    input: &mut ParseStream<'_>,
) -> Result<(u32, Option<u32>), SpannedError> {
    let min = number(input)?;
    let max = if !input.eat::<Token![,]>() {
        Some(min)
    } else if input.peek::<Digits>() {
        Some(number(input)?)
    } else {
        None
    };
    Ok((min, max))
}

/// `digit { digit }`, which fits in 32 bits.
fn number(input: &mut ParseStream<'_>) -> Result<u32, SpannedError> {
    let digits: Digits = input.parse()?;
    digits.text.parse().map_err(|_| {
        SpannedError::new(digits.at, ErrorKind::NumberTooLarge)
    })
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
        if !input.peek::<OpenBracket>() {
            return Ok(Self(vec![input.parse()?]));
        }
        let Bracketed(links) =
            input.parse::<Bracketed<Punctuated<_, Token![|]>>>()?;
        Ok(Self(links.into_iter().collect()))
    }
}

impl<'s, R: LinkRelation> Parse<'s> for LinkPattern<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Self::from_word(input.parse()?)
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
        let name = relation_name(input)?;
        let error = |kind| SpannedError::new(name.at, kind);
        let kind =
            RelationKind::from_name(name.text).ok_or_else(|| {
                error(ErrorKind::UnknownRelation(name.text.to_owned()))
            })?;
        let Parenthesized(arguments) = input
            .parse::<Parenthesized<Punctuated<Argument, Token![,]>>>()?;
        if arguments.len() != kind.arity() {
            return Err(error(ErrorKind::ArgumentCount {
                relation: name.text.to_owned(),
                expected: kind.arity(),
            }));
        }
        Ok(Self { kind, arguments })
    }
}

/// `relation_name`, an uppercase word of letters only.
fn relation_name<'s>(
    input: &mut ParseStream<'s>,
) -> Result<UpperWord<'s>, SpannedError> {
    let unexpected = input.error(ErrorKind::Expected("a relation name"));
    input
        .read::<UpperWord>()
        .filter(|word| word.text.bytes().all(|b| b.is_ascii_alphabetic()))
        .ok_or(unexpected)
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
