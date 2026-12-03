//! Turns walks as written, with names, into the checked HIR, with slots.

use link_grammar::LinkRelation;

use crate::error::{ErrorKind, SpannedError};
use crate::hir::{Hir, Origin, Quantifier};
use crate::scope::{Saved, Scope};
use crate::token::Ident;

impl<'s, R: LinkRelation> Hir<R, Ident<'s>> {
    /// The same walk with slots for names, which are visited in the order
    /// they're written. Fails on a name used before it is saved, and on
    /// `^` in a concept.
    pub(crate) fn resolve(
        &self,
        scope: &mut Scope<'s>,
    ) -> Result<Hir<R>, SpannedError> {
        Ok(match self {
            Self::Origin(origin) => Hir::Origin(origin.resolve(scope)?),
            Self::Step { link, end } => Hir::Step {
                link: *link,
                end: *end,
            },
            Self::Save(name) => Hir::Save(scope.save(*name)?),
            Self::Sequence(parts) => Hir::Sequence(
                parts
                    .iter()
                    .map(|part| part.resolve(scope))
                    .collect::<Result<_, _>>()?,
            ),
            Self::Choice(alternatives) => {
                Self::resolve_choice(alternatives, scope)?
            }
            Self::Repeat { item, quantifier } => {
                item.resolve_repeated(*quantifier, scope)?
            }
        })
    }

    /// The choice of `alternatives`, each starting from what was saved
    /// before it. Afterwards, a name counts as saved only when every
    /// alternative saved it.
    fn resolve_choice(
        alternatives: &[Self],
        scope: &mut Scope<'s>,
    ) -> Result<Hir<R>, SpannedError> {
        let before = scope.saved.clone();
        let mut common: Option<Saved> = None;
        let mut resolved = Vec::new();
        for alternative in alternatives {
            scope.saved = before.clone();
            resolved.push(alternative.resolve(scope)?);
            match &mut common {
                Some(common) => common.keep_common(&scope.saved),
                None => common = Some(scope.saved.clone()),
            }
        }
        scope.saved = common.expect("a choice has an alternative");
        Ok(Hir::Choice(resolved))
    }

    /// This, repeated as `quantifier` says. When it allows no copies,
    /// what this saves doesn't count afterwards.
    fn resolve_repeated(
        &self,
        quantifier: Quantifier,
        scope: &mut Scope<'s>,
    ) -> Result<Hir<R>, SpannedError> {
        let before = scope.saved.clone();
        let item = self.resolve(scope)?;
        if quantifier.min == 0 {
            scope.saved = before;
        }
        Ok(item.repeated(quantifier))
    }
}

impl<'s> Origin<Ident<'s>> {
    /// The same origin with a slot for its name.
    fn resolve(
        self,
        scope: &mut Scope<'s>,
    ) -> Result<Origin, SpannedError> {
        match self {
            Self::Anchor { end, at } if scope.allows_anchor() => {
                Ok(Origin::Anchor { end, at })
            }
            Self::Anchor { at, .. } => {
                Err(SpannedError::new(at, ErrorKind::AnchorInConcept))
            }
            Self::Saved(name) => scope.saved_slot(name).map(Origin::Saved),
        }
    }
}
