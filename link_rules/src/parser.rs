//! Reads a rules file straight into the [`Hir`], with one method per rule
//! of `rules/grammar.ebnf`, in its order. Names are resolved as they are
//! read, so each error points at the token that caused it.

use std::collections::{BTreeMap, BTreeSet};

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::error::{CompileError, ErrorKind};
use crate::hir::{
    Branch, ConceptSlots, End, Hir, Origin, Output, Quantifier, Rule,
};
use crate::lexer::{Lexer, Token, TokenKind};
use crate::link_pattern::{LinkPattern, SUBSCRIPT_POSITIONS};
use crate::scope::{Saved, Scope};

/// The rules in `source`, in file order, with their concepts inlined.
pub(crate) fn parse<R: LinkRelation>(
    source: &str,
) -> Result<Vec<Rule<R>>, CompileError> {
    Parser::new(source)?.file()
}

/// Reads one rules file from left to right.
struct Parser<'s, R: LinkRelation> {
    /// The whole file, for error positions.
    source: &'s str,
    /// Every token. The last one is `TokenKind::End`.
    tokens: Vec<Token<'s>>,
    /// The index of the next unread token. It stops at `End`.
    next: usize,
    /// The names of the rules and concepts so far.
    declared: BTreeSet<&'s str>,
    /// The walk of each concept so far, for the rules below to call. A
    /// `BTreeMap`, so nothing depends on hash order.
    concepts: BTreeMap<&'s str, Hir<R>>,
    /// The names of the branch or concept being read.
    scope: Scope<'s>,
}

impl<'s, R: LinkRelation> Parser<'s, R> {
    /// A parser at the start of `source`. Fails if some character starts
    /// no token.
    fn new(source: &'s str) -> Result<Self, CompileError> {
        Ok(Self {
            source,
            tokens: Lexer::new(source).tokens()?,
            next: 0,
            declared: BTreeSet::new(),
            concepts: BTreeMap::new(),
            scope: Scope::rule(),
        })
    }

    /// The next token, left unread.
    fn peek(&self) -> Token<'s> { self.tokens[self.next] }

    /// Reads the next token. Not named `next`, which Clippy keeps for
    /// iterators.
    fn advance(&mut self) -> Token<'s> {
        let token = self.peek();
        if token.kind != TokenKind::End {
            self.next += 1;
        }
        token
    }

    /// Reads a token of `kind` if it comes next.
    fn eat(&mut self, kind: TokenKind<'static>) -> bool {
        let found = self.peek().kind == kind;
        if found {
            self.advance();
        }
        found
    }

    /// Reads the token `kind`, or fails with ``expected `;` ``.
    fn expect(
        &mut self,
        kind: TokenKind<'static>,
    ) -> Result<(), CompileError> {
        if self.eat(kind) {
            return Ok(());
        }
        Err(self
            .error(self.peek().at, ErrorKind::ExpectedMark(kind.text())))
    }

    /// One or more of what `item` reads, with `separator` between them.
    fn separated<T>(
        &mut self,
        separator: TokenKind<'static>,
        item: fn(&mut Self) -> Result<T, CompileError>,
    ) -> Result<Vec<T>, CompileError> {
        let mut items = vec![item(self)?];
        while self.eat(separator) {
            items.push(item(self)?);
        }
        Ok(items)
    }

    /// "expected {what}" at `found`.
    fn expected(
        &self,
        what: &'static str,
        found: Token<'s>,
    ) -> CompileError {
        self.error(found.at, ErrorKind::Expected(what))
    }

    /// The error `kind` at the byte `at`.
    fn error(&self, at: usize, kind: ErrorKind) -> CompileError {
        CompileError::new(self.source, at, kind)
    }

    /// `{ concept | rule }`
    fn file(mut self) -> Result<Vec<Rule<R>>, CompileError> {
        let mut rules = Vec::new();
        loop {
            let first = self.peek();
            match first.kind {
                TokenKind::End => return Ok(rules),
                TokenKind::Concept => self.concept()?,
                TokenKind::Name(_) => rules.push(self.rule()?),
                _ => return Err(self.expected("a declaration", first)),
            }
        }
    }

    /// `"concept" name "(" name ")" block`. Its walk is kept for the rules
    /// below, which call it.
    fn concept(&mut self) -> Result<(), CompileError> {
        self.expect(TokenKind::Concept)?;
        let name = self.declared_name()?;
        self.expect(TokenKind::OpenParen)?;
        let parameter = self.name()?;
        // `concept noun(words)` would make the input and the output one
        // name.
        if matches!(parameter.text, "words" | "quantity") {
            return Err(self.error(
                parameter.at,
                ErrorKind::DuplicateName(parameter.text.to_owned()),
            ));
        }
        self.expect(TokenKind::CloseParen)?;
        self.scope = Scope::concept(parameter.text);
        let body = self.block()?;
        if !self.scope.saves_words() {
            return Err(self.error(
                name.at,
                ErrorKind::ConceptWithoutWords(name.text.to_owned()),
            ));
        }
        self.concepts.insert(name.text, body);
        Ok(())
    }

    /// `name "on" links branch { "|" branch } ";"`
    fn rule(&mut self) -> Result<Rule<R>, CompileError> {
        self.declared_name()?;
        self.expect(TokenKind::On)?;
        let anchor = self.links()?;
        let branches = self.separated(TokenKind::Pipe, Self::branch)?;
        self.expect(TokenKind::Semicolon)?;
        Ok(Rule { anchor, branches })
    }

    /// `block "=>" relation`. The relation's concepts run after the block.
    fn branch(&mut self) -> Result<Branch<R>, CompileError> {
        self.scope = Scope::rule();
        let path = self.block()?;
        self.expect(TokenKind::FatArrow)?;
        let (calls, output) = self.relation()?;
        Ok(Branch {
            path: Hir::sequence(vec![path, calls]),
            output,
        })
    }

    /// `"{" trip { "," trip } "}"`
    fn block(&mut self) -> Result<Hir<R>, CompileError> {
        self.expect(TokenKind::OpenBrace)?;
        let trips = self.separated(TokenKind::Comma, Self::trip)?;
        self.expect(TokenKind::CloseBrace)?;
        Ok(Hir::sequence(trips))
    }

    /// `origin { postfix } [ "->" sequence ]`
    fn trip(&mut self) -> Result<Hir<R>, CompileError> {
        let before = self.scope.saved.clone();
        let origin = Hir::Origin(self.origin()?);
        let origin = self.postfixed(origin, before)?;
        if !self.eat(TokenKind::Arrow) {
            return Ok(origin);
        }
        Ok(Hir::sequence(vec![origin, self.sequence()?]))
    }

    /// `"^" end | "@" name`. Only a rule has `^`, and `@` needs a saved
    /// name.
    fn origin(&mut self) -> Result<Origin, CompileError> {
        let first = self.advance();
        match first.kind {
            TokenKind::Caret if self.scope.allows_anchor() => {
                Ok(Origin::Anchor(self.end()?))
            }
            TokenKind::Caret => {
                Err(self.error(first.at, ErrorKind::AnchorInConcept))
            }
            TokenKind::At => {
                let name = self.name()?;
                let slot = self.scope.saved_slot(name.text);
                slot.map(Origin::Saved)
                    .map_err(|kind| self.error(name.at, kind))
            }
            _ => Err(self.expected("`^` or `@`", first)),
        }
    }

    /// `sequence { "|" sequence }`. Afterwards, a name counts as saved
    /// only when every alternative saved it.
    fn choice(&mut self) -> Result<Hir<R>, CompileError> {
        let before = self.scope.saved.clone();
        let mut alternatives = vec![self.sequence()?];
        let mut common = self.scope.saved.clone();
        while self.eat(TokenKind::Pipe) {
            self.scope.saved = before.clone();
            alternatives.push(self.sequence()?);
            common.keep_common(&self.scope.saved);
        }
        self.scope.saved = common;
        Ok(Hir::choice(alternatives))
    }

    /// `item { "->" item }`
    fn sequence(&mut self) -> Result<Hir<R>, CompileError> {
        Ok(Hir::sequence(self.separated(TokenKind::Arrow, Self::item)?))
    }

    /// `atom { postfix }`
    fn item(&mut self) -> Result<Hir<R>, CompileError> {
        let before = self.scope.saved.clone();
        let atom = self.atom()?;
        self.postfixed(atom, before)
    }

    /// `links end | "(" choice ")"`. A list of links becomes a choice in
    /// list order.
    fn atom(&mut self) -> Result<Hir<R>, CompileError> {
        let first = self.peek();
        match first.kind {
            TokenKind::OpenParen => {
                self.advance();
                let choice = self.choice()?;
                self.expect(TokenKind::CloseParen)?;
                Ok(choice)
            }
            TokenKind::OpenBracket | TokenKind::Upper(_) => {
                let links = self.links()?;
                let end = self.end()?;
                let steps = links
                    .into_iter()
                    .map(|link| Hir::Step { link, end })
                    .collect();
                Ok(Hir::choice(steps))
            }
            _ => Err(self.expected("a step", first)),
        }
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
    ) -> Result<Hir<R>, CompileError> {
        loop {
            if self.eat(TokenKind::Colon) {
                let name = self.name()?;
                let slot = self.scope.save(name.text);
                let slot =
                    slot.map_err(|kind| self.error(name.at, kind))?;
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
    fn end(&mut self) -> Result<End, CompileError> {
        let next = self.advance();
        match next.kind {
            TokenKind::Left => Ok(End::Left),
            TokenKind::Right => Ok(End::Right),
            _ => Err(self.expected("`.L` or `.R`", next)),
        }
    }

    /// `link | "[" link { "|" link } "]"`, in list order.
    fn links(&mut self) -> Result<Vec<LinkPattern<R>>, CompileError> {
        if !self.eat(TokenKind::OpenBracket) {
            return Ok(vec![self.link()?]);
        }
        let links = self.separated(TokenKind::Pipe, Self::link)?;
        self.expect(TokenKind::CloseBracket)?;
        Ok(links)
    }

    /// One link label, as the pattern it writes.
    ///
    /// `MVp -> at least MVp`, `PP! -> exactly PP`
    fn link(&mut self) -> Result<LinkPattern<R>, CompileError> {
        let next = self.advance();
        let TokenKind::Upper(word) = next.kind else {
            return Err(self.expected("a link", next));
        };
        let label = word.strip_suffix('!');
        let exact = label.is_some();
        let label = label.unwrap_or(word);
        let code_end = label
            .find(|c: char| !c.is_ascii_uppercase())
            .unwrap_or(label.len());
        let (code, subscript) = label.split_at(code_end);
        if subscript.contains(|c: char| c.is_ascii_uppercase()) {
            return Err(self.expected("a link", next));
        }
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(self.error(next.at, ErrorKind::SubscriptTooLong));
        }
        let relation = relation_named(code).ok_or_else(|| {
            self.error(next.at, ErrorKind::UnknownLink(code.to_owned()))
        })?;
        Ok(match exact {
            true => LinkPattern::exact(relation, subscript),
            false => LinkPattern::at_least(relation, subscript),
        })
    }

    /// `"?" | "*" | "+" | range`, if one comes next.
    fn quantifier(&mut self) -> Result<Option<Quantifier>, CompileError> {
        let (min, max) = match self.peek().kind {
            TokenKind::Question => (0, Some(1)),
            TokenKind::Star => (0, None),
            TokenKind::Plus => (1, None),
            TokenKind::OpenBrace => return self.range().map(Some),
            _ => return Ok(None),
        };
        self.advance();
        Ok(Some(Quantifier { min, max }))
    }

    /// `"{" number [ "," [ number ] ] "}"`
    ///
    /// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
    fn range(&mut self) -> Result<Quantifier, CompileError> {
        let brace = self.advance();
        let min = self.number()?;
        let max = if !self.eat(TokenKind::Comma) {
            Some(min)
        } else if let TokenKind::Number(_) = self.peek().kind {
            Some(self.number()?)
        } else {
            None
        };
        self.expect(TokenKind::CloseBrace)?;
        if max.is_some_and(|max| max < min) {
            return Err(self.error(brace.at, ErrorKind::EmptyRepetition));
        }
        Ok(Quantifier { min, max })
    }

    /// `digit { digit }`, which fits in 32 bits.
    fn number(&mut self) -> Result<u32, CompileError> {
        let next = self.advance();
        let TokenKind::Number(digits) = next.kind else {
            return Err(self.expected("a number", next));
        };
        digits
            .parse()
            .map_err(|_| self.error(next.at, ErrorKind::NumberTooLarge))
    }

    /// `relation_name "(" argument { "," argument } ")"`, with the walk
    /// that runs its concepts.
    fn relation(&mut self) -> Result<(Hir<R>, Output), CompileError> {
        let name = self.relation_name()?;
        let kind =
            RelationKind::from_name(name.text).ok_or_else(|| {
                self.error(
                    name.at,
                    ErrorKind::UnknownRelation(name.text.to_owned()),
                )
            })?;
        self.expect(TokenKind::OpenParen)?;
        let calls = self.separated(TokenKind::Comma, Self::argument)?;
        self.expect(TokenKind::CloseParen)?;
        if calls.len() != kind.arity() {
            return Err(self.error(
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
    ) -> Result<(Hir<R>, ConceptSlots), CompileError> {
        let concept = self.name()?;
        self.expect(TokenKind::OpenParen)?;
        let word = self.name()?;
        self.expect(TokenKind::CloseParen)?;
        let Some(body) = self.concepts.get(concept.text) else {
            return Err(self.error(
                concept.at,
                ErrorKind::UnknownConcept(concept.text.to_owned()),
            ));
        };
        let slot = self.scope.saved_slot(word.text);
        let slot = slot.map_err(|kind| self.error(word.at, kind))?;
        Ok(self.scope.call(body, slot))
    }

    /// A rule's or a concept's name, which no other declaration has.
    fn declared_name(&mut self) -> Result<Name<'s>, CompileError> {
        let name = self.name()?;
        if !self.declared.insert(name.text) {
            return Err(self.error(
                name.at,
                ErrorKind::DuplicateName(name.text.to_owned()),
            ));
        }
        Ok(name)
    }

    /// `name`, a lowercase word that isn't a keyword.
    fn name(&mut self) -> Result<Name<'s>, CompileError> {
        let next = self.advance();
        let TokenKind::Name(text) = next.kind else {
            return Err(self.expected("a name", next));
        };
        Ok(Name { text, at: next.at })
    }

    /// `relation_name`, an uppercase word of letters only.
    fn relation_name(&mut self) -> Result<Name<'s>, CompileError> {
        let next = self.advance();
        match next.kind {
            TokenKind::Upper(text)
                if text.bytes().all(|b| b.is_ascii_alphabetic()) =>
            {
                Ok(Name { text, at: next.at })
            }
            _ => Err(self.expected("a relation name", next)),
        }
    }
}

/// An identifier and where it starts, for errors about it.
#[derive(Debug, Clone, Copy)]
struct Name<'s> {
    /// The identifier, borrowed from the source.
    text: &'s str,
    /// The byte where it starts.
    at: usize,
}

/// The relation whose code is `code`. Idioms (`_I`) can't be named.
fn relation_named<R: LinkRelation>(code: &str) -> Option<R> {
    // `from_number` gives the idiom relation past the last code, so this
    // ends.
    (0..)
        .map(R::from_number)
        .take_while(|relation| relation.code() != "_I")
        .find(|relation| relation.code() == code)
}
