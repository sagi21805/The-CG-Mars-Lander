//! A walk, read straight into the checked HIR's [`Walk`], with its
//! origins in their final type and each save as its [`Scope`] resolves
//! it, down to a step's list of links and the label each link writes.

use std::iter::once;

use link_grammar::{LinkRelation, LinkSide};

use super::scope::{Scope, spanned};
use super::stream::{
    Braced, Bracketed, Parenthesized, Parse, ParseStream,
};
use super::token::{Ident, QuotedWord, UpperWord};
use crate::error::{ErrorKind, SpannedError};
use crate::hir::{
    AnchorOrigin, ConceptOrigin, LinkPattern, Links, Matching, Move, Path,
    Quantifier, Repeat, SUBSCRIPT_POSITIONS, Step, Trip, Walk, Words,
};

/// `"{" trip { "," trip } "}"`, whose trips start at an `O` and save to
/// `scope`.
pub(super) fn block<'s, R: LinkRelation, O: Parse<'s>, S: Scope<'s>>(
    input: &mut ParseStream<'s>,
    scope: &mut S,
) -> Result<Walk<R, O, S::Name>, SpannedError> {
    let Braced(trips) = Braced::parse_with(input, |input| {
        input.separated::<Token![,], _>(|input| trip(input, scope))
    })?;
    Ok(Walk { trips })
}

/// `origin [ ":" name ] { "->" item }`, starting at an `O`.
fn trip<'s, R: LinkRelation, O: Parse<'s>, S: Scope<'s>>(
    input: &mut ParseStream<'s>,
    scope: &mut S,
) -> Result<Trip<R, O, S::Name>, SpannedError> {
    let origin = input.parse()?;
    let mut moves = Vec::new();
    if input.eat::<Token![:]>() {
        let name: Ident = input.parse()?;
        moves.push(Move::Save(spanned(name, scope.save(name.text))?));
    }
    while input.eat::<Token![->]>() {
        moves.extend(item(input, scope)?);
    }
    Ok(Trip {
        origin,
        path: Path(moves),
    })
}

/// `"^" side`, the only origin a rule has, because it reads saved words
/// only through the concepts its relation calls.
impl<'s> Parse<'s> for AnchorOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![^]>()?;
        input.parse().map(Self)
    }
}

/// `"@" "origin"`, the only origin a concept has, because it has no
/// starting link.
impl<'s> Parse<'s> for ConceptOrigin {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.parse::<Token![@]>()?;
        let name: Ident = input.parse()?;
        (name.text == "origin").then_some(Self).ok_or_else(|| {
            let kind = ErrorKind::ConceptOrigin(name.text.to_owned());
            SpannedError::new(name.at, kind)
        })
    }
}

/// `step [ ":" name ] [ quantifier ] | words`. A quantifier repeats the
/// save too, so the save is resolved once the quantifier is known.
///
/// `[X].L:a*` -> `Repeat { step: [X].L, save: Some(a), quantifier: Star }`
fn item<'s, R: LinkRelation, S: Scope<'s>>(
    input: &mut ParseStream<'s>,
    scope: &mut S,
) -> Result<Vec<Move<R, S::Name>>, SpannedError> {
    if let Some(words) = input.parse()? {
        return Ok(vec![Move::Test(words)]);
    }
    let step = input.parse()?;
    let name: Option<Ident> = input
        .eat::<Token![:]>()
        .then(|| input.parse())
        .transpose()?;
    Ok(match input.parse::<Option<Quantifier>>()? {
        Some(quantifier) => {
            let save = name
                .map(|name| {
                    spanned(
                        name,
                        scope.repeated_save(name.text, quantifier),
                    )
                })
                .transpose()?;
            vec![Move::Repeat(Repeat {
                step,
                save,
                quantifier,
            })]
        }
        None => {
            let save = name
                .map(|name| spanned(name, scope.save(name.text)))
                .transpose()?;
            once(Move::Step(step)).chain(save.map(Move::Save)).collect()
        }
    })
}

/// `"(" word { "|" word } ")"`
impl<'s> Parse<'s> for Words {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        let Parenthesized(words) =
            Parenthesized::parse_with(input, |input| {
                input.separated::<Token![|], _>(|input| {
                    let word: QuotedWord = input.parse()?;
                    Ok(word.text.to_owned())
                })
            })?;
        Ok(Self(words))
    }
}

/// `links side`
impl<'s, R: LinkRelation> Parse<'s> for Step<R> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Ok(Self {
            links: input.parse()?,
            side: input.parse()?,
        })
    }
}

/// `"?" | "*" | "+"`
impl<'s> Parse<'s> for Quantifier {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        if input.eat::<Token![?]>() {
            return Ok(Self::Optional);
        }
        if input.eat::<Token![*]>() {
            return Ok(Self::Star);
        }
        if input.eat::<Token![+]>() {
            return Ok(Self::Plus);
        }
        Err(input.error(ErrorKind::Expected("`?`, `*` or `+`")))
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
        let Bracketed(patterns) = Bracketed::parse_with(input, |input| {
            input.separated::<Token![|], _>(LinkPattern::parse)
        })?;
        Ok(Self(patterns))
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
    /// `MVp -> MVp, AtLeast`, `PP! -> PP, Exact`
    fn from_word(word: UpperWord<'_>) -> Result<Self, SpannedError> {
        match word.text.strip_suffix('!') {
            Some(label) => {
                Self::from_label(label, Matching::Exact, word.at)
            }
            None => {
                Self::from_label(word.text, Matching::AtLeast, word.at)
            }
        }
    }

    /// The pattern of a label without its `!`, such as `MVp`, which starts
    /// at the byte `at`.
    fn from_label(
        label: &str,
        matching: Matching,
        at: usize,
    ) -> Result<Self, SpannedError> {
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
        Ok(Self::new(relation, subscript, matching))
    }
}
