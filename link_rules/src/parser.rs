//! Reads a rules file straight into the [`Hir`], with one method per rule
//! of `rules/grammar.ebnf`, in its order. Names are resolved as they are
//! read, so each error points at the token that caused it.

use std::collections::{BTreeMap, BTreeSet};

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::error::{CompileError, ErrorKind, SpannedError};
use crate::hir::{
    Branch, ConceptSlots, End, Hir, Origin, Output, Quantifier, Rule,
};
use crate::link_pattern::{LinkPattern, SUBSCRIPT_POSITIONS};
use crate::parse::ParseStream;
use crate::scope::{Saved, Scope};
use crate::token::{
    CloseBrace, CloseBracket, CloseParen, Digits, Ident, OpenBrace,
    OpenBracket, OpenParen, Token, UpperWord,
};

/// The rules in `source`, in file order, with their concepts inlined.
pub(crate) fn parse<R: LinkRelation>(
    source: &str,
) -> Result<Vec<Rule<R>>, CompileError> {
    Parser::new(source)
        .file()
        .map_err(|error| CompileError::new(source, error))
}

/// Reads one rules file from left to right.
struct Parser<'s, R: LinkRelation> {
    /// The unread tokens.
    input: ParseStream<'s>,
    /// The names of the rules and concepts so far.
    declared: BTreeSet<&'s str>,
    /// The walk of each concept so far, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concepts: BTreeMap<&'s str, Hir<R>>,
    /// The names of the branch or concept being read.
    scope: Scope<'s>,
}

impl<'s, R: LinkRelation> Parser<'s, R> {
    /// A parser at the start of `source`.
    fn new(source: &'s str) -> Self {
        Self {
            input: ParseStream::new(source),
            declared: BTreeSet::new(),
            concepts: BTreeMap::new(),
            scope: Scope::rule(),
        }
    }

    /// One or more of what `item` reads, with a `P` between them.
    fn separated<P: Token<'s>, T>(
        &mut self,
        item: fn(&mut Self) -> Result<T, SpannedError>,
    ) -> Result<Vec<T>, SpannedError> {
        let mut items = vec![item(self)?];
        while self.input.eat::<P>() {
            items.push(item(self)?);
        }
        Ok(items)
    }

    /// `{ concept | rule }`
    fn file(mut self) -> Result<Vec<Rule<R>>, SpannedError> {
        let mut rules = Vec::new();
        while !self.input.is_empty() {
            if self.input.peek::<Token![concept]>() {
                self.concept()?;
                continue;
            }
            if !self.input.peek::<Ident>() {
                let kind = ErrorKind::Expected("a declaration");
                return Err(self.input.error(kind));
            }
            rules.push(self.rule()?);
        }
        Ok(rules)
    }

    /// `"concept" ":" name "(" name ")" block`. Its walk is kept for the
    /// rules below, which call it.
    fn concept(&mut self) -> Result<(), SpannedError> {
        self.input.token::<Token![concept]>()?;
        self.input.token::<Token![:]>()?;
        let name = self.declared_name()?;
        self.input.token::<OpenParen>()?;
        let parameter = self.input.token::<Ident>()?;
        // `concept:noun(words)` would make the input and the output one
        // name.
        if matches!(parameter.text, "words" | "quantity") {
            return Err(SpannedError::new(
                parameter.at,
                ErrorKind::DuplicateName(parameter.text.to_owned()),
            ));
        }
        self.input.token::<CloseParen>()?;
        self.scope = Scope::concept(parameter.text);
        let body = self.block()?;
        if !self.scope.saves_words() {
            return Err(SpannedError::new(
                name.at,
                ErrorKind::ConceptWithoutWords(name.text.to_owned()),
            ));
        }
        self.concepts.insert(name.text, body);
        Ok(())
    }

    /// `name ":" "on" "(" links ")" branch { "|" branch } ";"`
    fn rule(&mut self) -> Result<Rule<R>, SpannedError> {
        self.declared_name()?;
        self.input.token::<Token![:]>()?;
        self.input.token::<Token![on]>()?;
        self.input.token::<OpenParen>()?;
        let anchor = self.links()?;
        self.input.token::<CloseParen>()?;
        let branches = self.separated::<Token![|], _>(Self::branch)?;
        self.input.token::<Token![;]>()?;
        Ok(Rule { anchor, branches })
    }

    /// `block "=>" relation`. The relation's concepts run after the block.
    fn branch(&mut self) -> Result<Branch<R>, SpannedError> {
        self.scope = Scope::rule();
        let path = self.block()?;
        self.input.token::<Token![=>]>()?;
        let (calls, output) = self.relation()?;
        Ok(Branch {
            path: Hir::sequence(vec![path, calls]),
            output,
        })
    }

    /// `"{" trip { "," trip } "}"`
    fn block(&mut self) -> Result<Hir<R>, SpannedError> {
        self.input.token::<OpenBrace>()?;
        let trips = self.separated::<Token![,], _>(Self::trip)?;
        self.input.token::<CloseBrace>()?;
        Ok(Hir::sequence(trips))
    }

    /// `origin { postfix } [ "->" sequence ]`
    fn trip(&mut self) -> Result<Hir<R>, SpannedError> {
        let before = self.scope.saved.clone();
        let origin = Hir::Origin(self.origin()?);
        let origin = self.postfixed(origin, before)?;
        if !self.input.eat::<Token![->]>() {
            return Ok(origin);
        }
        Ok(Hir::sequence(vec![origin, self.sequence()?]))
    }

    /// `"^" end | "@" name`. Only a rule has `^`, and `@` needs a saved
    /// name.
    fn origin(&mut self) -> Result<Origin, SpannedError> {
        let at = self.input.next_at();
        if self.input.eat::<Token![^]>() {
            if !self.scope.allows_anchor() {
                let kind = ErrorKind::AnchorInConcept;
                return Err(SpannedError::new(at, kind));
            }
            return Ok(Origin::Anchor(self.end()?));
        }
        if self.input.eat::<Token![@]>() {
            let name = self.input.token::<Ident>()?;
            let slot = self.scope.saved_slot(name.text);
            return slot
                .map(Origin::Saved)
                .map_err(|kind| SpannedError::new(name.at, kind));
        }
        Err(self.input.error(ErrorKind::Expected("`^` or `@`")))
    }

    /// `sequence { "|" sequence }`. Afterwards, a name counts as saved
    /// only when every alternative saved it.
    fn choice(&mut self) -> Result<Hir<R>, SpannedError> {
        let before = self.scope.saved.clone();
        let mut alternatives = vec![self.sequence()?];
        let mut common = self.scope.saved.clone();
        while self.input.eat::<Token![|]>() {
            self.scope.saved = before.clone();
            alternatives.push(self.sequence()?);
            common.keep_common(&self.scope.saved);
        }
        self.scope.saved = common;
        Ok(Hir::choice(alternatives))
    }

    /// `item { "->" item }`
    fn sequence(&mut self) -> Result<Hir<R>, SpannedError> {
        let items = self.separated::<Token![->], _>(Self::item)?;
        Ok(Hir::sequence(items))
    }

    /// `atom { postfix }`
    fn item(&mut self) -> Result<Hir<R>, SpannedError> {
        let before = self.scope.saved.clone();
        let atom = self.atom()?;
        self.postfixed(atom, before)
    }

    /// `links end | "(" choice ")"`. A list of links becomes a choice in
    /// list order.
    fn atom(&mut self) -> Result<Hir<R>, SpannedError> {
        if self.input.eat::<OpenParen>() {
            let choice = self.choice()?;
            self.input.token::<CloseParen>()?;
            return Ok(choice);
        }
        if !self.input.peek::<OpenBracket>()
            && !self.input.peek::<UpperWord>()
        {
            return Err(self.input.error(ErrorKind::Expected("a step")));
        }
        let links = self.links()?;
        let end = self.end()?;
        let steps = links
            .into_iter()
            .map(|link| Hir::Step { link, end })
            .collect();
        Ok(Hir::choice(steps))
    }

    /// `{ postfix }` applied to `hir` from left to right. `before` is what
    /// was saved before `hir`, which a quantifier that allows no copies
    /// returns to.
    ///
    /// `x:a*` -> `(x:a)*`, `x*:a` -> `(x*):a`
    fn postfixed(
        &mut self,
        mut hir: Hir<R>,
        before: Saved,
    ) -> Result<Hir<R>, SpannedError> {
        loop {
            if self.input.eat::<Token![:]>() {
                let name = self.input.token::<Ident>()?;
                let slot = self.scope.save(name.text);
                let slot =
                    slot.map_err(|kind| SpannedError::new(name.at, kind))?;
                hir = Hir::sequence(vec![hir, Hir::Save(slot)]);
                continue;
            }
            let Some(quantifier) = self.quantifier()? else {
                return Ok(hir);
            };
            if quantifier.min == 0 {
                self.scope.saved = before.clone();
            }
            hir = hir.repeated(quantifier);
        }
    }

    /// `".L" | ".R"`
    fn end(&mut self) -> Result<End, SpannedError> {
        if self.input.eat::<Token![.L]>() {
            return Ok(End::Left);
        }
        if self.input.eat::<Token![.R]>() {
            return Ok(End::Right);
        }
        Err(self.input.error(ErrorKind::Expected("`.L` or `.R`")))
    }

    /// `link | "[" link { "|" link } "]"`, in list order.
    fn links(&mut self) -> Result<Vec<LinkPattern<R>>, SpannedError> {
        if !self.input.eat::<OpenBracket>() {
            return Ok(vec![self.link()?]);
        }
        let links = self.separated::<Token![|], _>(Self::link)?;
        self.input.token::<CloseBracket>()?;
        Ok(links)
    }

    /// One link label, as the pattern it writes.
    ///
    /// `MVp -> at least MVp`, `PP! -> exactly PP`
    fn link(&mut self) -> Result<LinkPattern<R>, SpannedError> {
        let word = self.input.token::<UpperWord>()?;
        let label = word.text.strip_suffix('!');
        let exact = label.is_some();
        let label = label.unwrap_or(word.text);
        let code_end = label
            .find(|c: char| !c.is_ascii_uppercase())
            .unwrap_or(label.len());
        let (code, subscript) = label.split_at(code_end);
        let error = |kind| SpannedError::new(word.at, kind);
        if subscript.contains(|c: char| c.is_ascii_uppercase()) {
            return Err(error(ErrorKind::Expected("a link")));
        }
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(error(ErrorKind::SubscriptTooLong));
        }
        let relation = R::from_code(code).ok_or_else(|| {
            error(ErrorKind::UnknownLink(code.to_owned()))
        })?;
        Ok(match exact {
            true => LinkPattern::exact(relation, subscript),
            false => LinkPattern::at_least(relation, subscript),
        })
    }

    /// `"?" | "*" | "+" | range`, if one comes next.
    fn quantifier(&mut self) -> Result<Option<Quantifier>, SpannedError> {
        if self.input.peek::<OpenBrace>() {
            return self.range().map(Some);
        }
        let (min, max) = if self.input.eat::<Token![?]>() {
            (0, Some(1))
        } else if self.input.eat::<Token![*]>() {
            (0, None)
        } else if self.input.eat::<Token![+]>() {
            (1, None)
        } else {
            return Ok(None);
        };
        Ok(Some(Quantifier { min, max }))
    }

    /// `"{" number [ "," [ number ] ] "}"`
    ///
    /// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
    fn range(&mut self) -> Result<Quantifier, SpannedError> {
        let brace_at = self.input.next_at();
        self.input.token::<OpenBrace>()?;
        let min = self.number()?;
        let max = if !self.input.eat::<Token![,]>() {
            Some(min)
        } else if self.input.peek::<Digits>() {
            Some(self.number()?)
        } else {
            None
        };
        self.input.token::<CloseBrace>()?;
        if max.is_some_and(|max| max < min) {
            let kind = ErrorKind::EmptyRepetition;
            return Err(SpannedError::new(brace_at, kind));
        }
        Ok(Quantifier { min, max })
    }

    /// `digit { digit }`, which fits in 32 bits.
    fn number(&mut self) -> Result<u32, SpannedError> {
        let digits = self.input.token::<Digits>()?;
        digits.text.parse().map_err(|_| {
            SpannedError::new(digits.at, ErrorKind::NumberTooLarge)
        })
    }

    /// `relation_name "(" argument { "," argument } ")"`, with the walk
    /// that runs its concepts.
    fn relation(&mut self) -> Result<(Hir<R>, Output), SpannedError> {
        let name = self.relation_name()?;
        let kind =
            RelationKind::from_name(name.text).ok_or_else(|| {
                SpannedError::new(
                    name.at,
                    ErrorKind::UnknownRelation(name.text.to_owned()),
                )
            })?;
        self.input.token::<OpenParen>()?;
        let calls = self.separated::<Token![,], _>(Self::argument)?;
        self.input.token::<CloseParen>()?;
        if calls.len() != kind.arity() {
            return Err(SpannedError::new(
                name.at,
                ErrorKind::ArgumentCount {
                    relation: name.text.to_owned(),
                    expected: kind.arity(),
                },
            ));
        }
        let (walks, arguments) = calls.into_iter().unzip();
        let output = Output {
            kind,
            arguments,
            slots: self.scope.slots(),
        };
        Ok((Hir::sequence(walks), output))
    }

    /// `name "(" name ")"`, a call of a concept declared above, from a
    /// saved word.
    fn argument(
        &mut self,
    ) -> Result<(Hir<R>, ConceptSlots), SpannedError> {
        let concept = self.input.token::<Ident>()?;
        self.input.token::<OpenParen>()?;
        let word = self.input.token::<Ident>()?;
        self.input.token::<CloseParen>()?;
        let Some(body) = self.concepts.get(concept.text) else {
            return Err(SpannedError::new(
                concept.at,
                ErrorKind::UnknownConcept(concept.text.to_owned()),
            ));
        };
        let slot = self.scope.saved_slot(word.text);
        let slot =
            slot.map_err(|kind| SpannedError::new(word.at, kind))?;
        Ok(self.scope.call(body, slot))
    }

    /// A rule's or a concept's name, which no other declaration has.
    fn declared_name(&mut self) -> Result<Ident<'s>, SpannedError> {
        let name = self.input.token::<Ident>()?;
        if !self.declared.insert(name.text) {
            return Err(SpannedError::new(
                name.at,
                ErrorKind::DuplicateName(name.text.to_owned()),
            ));
        }
        Ok(name)
    }

    /// `relation_name`, an uppercase word of letters only.
    fn relation_name(&mut self) -> Result<UpperWord<'s>, SpannedError> {
        let unexpected =
            self.input.error(ErrorKind::Expected("a relation name"));
        self.input
            .read::<UpperWord>()
            .filter(|word| {
                word.text.bytes().all(|b| b.is_ascii_alphabetic())
            })
            .ok_or(unexpected)
    }
}
