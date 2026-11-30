//! Turns the syntax tree into the [`Hir`], resolving every name and
//! reporting every error of the grammar's Meaning list.

use std::collections::{BTreeMap, BTreeSet};
use std::range::Range;

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use super::check::Saved;
use super::{
    Branch, ConceptIndex, Hir, HirErrorKind, Origin, Output, Rule,
    RuleSet, Slot,
};
use crate::error::{CompileError, Position};
use crate::link_pattern::LinkPattern;
use crate::syntax::ast;

/// The file's declarations by name, shared by every translation.
pub(crate) struct Translator<'a, 's> {
    /// The whole file, for error positions.
    source: &'s str,
    /// The syntax tree of `source`.
    file: &'a ast::File<'s>,
    /// The fragments to inline. A `BTreeMap`, so nothing depends on hash
    /// order.
    fragments: BTreeMap<&'s str, &'a ast::Fragment<'s>>,
    /// Each concept's index, to resolve relation arguments.
    concepts: BTreeMap<&'s str, ConceptIndex>,
}

impl<'a, 's> Translator<'a, 's> {
    /// The tables of `file`, the syntax tree of `source`. Fails when two
    /// declarations share a name.
    pub(crate) fn new(
        source: &'s str,
        file: &'a ast::File<'s>,
    ) -> Result<Self, CompileError> {
        let mut translator = Self {
            source,
            file,
            fragments: BTreeMap::new(),
            concepts: BTreeMap::new(),
        };
        let mut declared = BTreeSet::new();
        for declaration in &file.declarations {
            let name = declaration.name();
            if !declared.insert(name.text) {
                return Err(translator.error(
                    name.span,
                    HirErrorKind::DuplicateName(name.text.to_owned()),
                ));
            }
            translator.add(declaration);
        }
        Ok(translator)
    }

    /// The checked rules and concepts of the file, in file order.
    pub(crate) fn rule_set<R: LinkRelation>(
        &self,
    ) -> Result<RuleSet<R>, CompileError> {
        let mut rule_set = RuleSet {
            rules: Vec::new(),
            concepts: Vec::new(),
        };
        for declaration in &self.file.declarations {
            match declaration {
                ast::Declaration::Rule(rule) => {
                    rule_set.rules.push(self.rule(rule)?);
                }
                ast::Declaration::Concept(concept) => {
                    rule_set.concepts.push(self.concept(concept)?);
                }
                ast::Declaration::Fragment(fragment) => {
                    self.check_fragment::<R>(fragment)?;
                }
            }
        }
        Ok(rule_set)
    }

    /// Adds `declaration` to the table of its kind.
    fn add(&mut self, declaration: &'a ast::Declaration<'s>) {
        match declaration {
            ast::Declaration::Fragment(fragment) => {
                self.fragments.insert(fragment.name.text, fragment);
            }
            ast::Declaration::Concept(concept) => {
                let index = ConceptIndex(
                    u16::try_from(self.concepts.len())
                        .expect("a file has fewer than 65536 concepts"),
                );
                self.concepts.insert(concept.name.text, index);
            }
            ast::Declaration::Rule(_) => {}
        }
    }

    /// `name on links: branch | ..;`
    fn rule<R: LinkRelation>(
        &self,
        rule: &ast::Rule<'s>,
    ) -> Result<Rule<R>, CompileError> {
        Ok(Rule {
            anchor: self.patterns(&rule.anchor)?,
            branches: rule
                .branches
                .iter()
                .map(|branch| self.branch(branch))
                .collect::<Result<_, _>>()?,
        })
    }

    /// `path => relation`
    fn branch<R: LinkRelation>(
        &self,
        branch: &ast::Branch<'s>,
    ) -> Result<Branch<R>, CompileError> {
        let mut scope = Scope::new(self, Names::Branch(Vec::new()));
        let path = scope.path(&branch.path)?;
        let saved = scope.saved_after(&path, Saved::default())?;
        let output = scope.output(&branch.relation, &saved)?;
        Ok(Branch { path, output })
    }

    /// `concept name(parameter) { path }`, which must save `words`.
    fn concept<R: LinkRelation>(
        &self,
        concept: &ast::Concept<'s>,
    ) -> Result<Hir<R>, CompileError> {
        let parameter = concept.parameter;
        // `concept noun(words)` would make the input and the output one
        // name.
        if matches!(parameter.text, "words" | "quantity") {
            return Err(self.error(
                parameter.span,
                HirErrorKind::DuplicateName(parameter.text.to_owned()),
            ));
        }
        let mut scope = Scope::new(self, Names::concept(parameter.text));
        let path = scope.path(&concept.path)?;
        let saved =
            scope.saved_after(&path, Saved::of(Slot::PARAMETER))?;
        if !saved.contains(Slot::WORDS) {
            return Err(self.error(
                concept.name.span,
                HirErrorKind::ConceptWithoutWords(
                    concept.name.text.to_owned(),
                ),
            ));
        }
        Ok(path)
    }

    /// Translates `fragment` on its own, so one that nothing uses is
    /// still checked.
    fn check_fragment<R: LinkRelation>(
        &self,
        fragment: &ast::Fragment<'s>,
    ) -> Result<(), CompileError> {
        Scope::new(self, Names::Branch(Vec::new()))
            .fragment::<R>(&fragment.name)
            .map(drop)
    }

    /// The patterns of `links`, in list order.
    fn patterns<R: LinkRelation>(
        &self,
        links: &ast::Links<'s>,
    ) -> Result<Vec<LinkPattern<R>>, CompileError> {
        links
            .alternatives
            .iter()
            .map(|link| self.pattern(link))
            .collect()
    }

    /// The pattern `link` writes.
    ///
    /// `MVp -> at least MVp`, `PP! -> exactly PP`
    fn pattern<R: LinkRelation>(
        &self,
        link: &ast::Link<'s>,
    ) -> Result<LinkPattern<R>, CompileError> {
        let relation = relation_named(link.code).ok_or_else(|| {
            self.error(
                link.span,
                HirErrorKind::UnknownLink(link.code.to_owned()),
            )
        })?;
        Ok(match link.exact {
            true => LinkPattern::exact(relation, link.subscript),
            false => LinkPattern::at_least(relation, link.subscript),
        })
    }

    /// The fragment declared as `name`.
    fn fragment_named(
        &self,
        name: &ast::Name<'s>,
    ) -> Result<&'a ast::Fragment<'s>, CompileError> {
        self.fragments.get(name.text).copied().ok_or_else(|| {
            self.error(
                name.span,
                HirErrorKind::UnknownFragment(name.text.to_owned()),
            )
        })
    }

    /// The index of the concept declared as `name`.
    fn concept_named(
        &self,
        name: &ast::Name<'s>,
    ) -> Result<ConceptIndex, CompileError> {
        self.concepts.get(name.text).copied().ok_or_else(|| {
            self.error(
                name.span,
                HirErrorKind::UnknownConcept(name.text.to_owned()),
            )
        })
    }

    /// The error `kind` where `span` starts.
    fn error(
        &self,
        span: Range<usize>,
        kind: HirErrorKind,
    ) -> CompileError {
        CompileError::new(Position::at(self.source, span.start), kind)
    }
}

/// The state of translating one branch or concept.
struct Scope<'t, 'a, 's> {
    /// The file-wide tables.
    translator: &'t Translator<'a, 's>,
    /// The names this scope may save, and their slots.
    names: Names<'s>,
    /// Where each slot is first used with `@`, so the saved-before-used
    /// check can point at it.
    first_use: BTreeMap<Slot, Range<usize>>,
    /// The fragments being inlined now, to catch recursion.
    expanding: Vec<&'s str>,
}

impl<'t, 'a, 's> Scope<'t, 'a, 's> {
    /// A scope with nothing seen yet.
    fn new(translator: &'t Translator<'a, 's>, names: Names<'s>) -> Self {
        Self {
            translator,
            names,
            first_use: BTreeMap::new(),
            expanding: Vec::new(),
        }
    }

    /// `trip { "," trip }`
    fn path<R: LinkRelation>(
        &mut self,
        path: &ast::Path<'s>,
    ) -> Result<Hir<R>, CompileError> {
        let trips = path
            .trips
            .iter()
            .map(|trip| self.trip(trip))
            .collect::<Result<_, _>>()?;
        Ok(Hir::sequence(trips))
    }

    /// A walk from an origin, or a repeated group of trips.
    fn trip<R: LinkRelation>(
        &mut self,
        trip: &ast::Trip<'s>,
    ) -> Result<Hir<R>, CompileError> {
        match trip {
            ast::Trip::Walk {
                origin,
                postfixes,
                items,
            } => {
                let origin = Hir::Origin(self.origin(*origin)?);
                let mut parts = vec![self.postfixed(origin, postfixes)?];
                for item in items {
                    parts.push(self.item(item)?);
                }
                Ok(Hir::sequence(parts))
            }
            ast::Trip::Group { path, quantifiers } => {
                let path = self.path(path)?;
                Ok(quantifiers.iter().fold(path, |hir, &quantifier| {
                    hir.repeated(quantifier)
                }))
            }
        }
    }

    /// `^.L`, `^.R` or `@name`.
    fn origin(
        &mut self,
        origin: ast::Origin<'s>,
    ) -> Result<Origin, CompileError> {
        match origin {
            ast::Origin::Anchor { end, span } => match self.names {
                Names::Branch(_) => Ok(Origin::Anchor(end)),
                Names::Concept(_) => Err(self
                    .translator
                    .error(span, HirErrorKind::AnchorInConcept)),
            },
            ast::Origin::Saved(name) => {
                let slot = self.slot(name)?;
                self.first_use.entry(slot).or_insert(name.span);
                Ok(Origin::Saved(slot))
            }
        }
    }

    /// `sequence { "|" sequence }`, as a choice in written order.
    fn steps<R: LinkRelation>(
        &mut self,
        steps: &ast::Steps<'s>,
    ) -> Result<Hir<R>, CompileError> {
        let alternatives = steps
            .alternatives
            .iter()
            .map(|sequence| self.sequence(sequence))
            .collect::<Result<_, _>>()?;
        Ok(Hir::choice(alternatives))
    }

    /// `item { "->" item }`
    fn sequence<R: LinkRelation>(
        &mut self,
        sequence: &ast::Sequence<'s>,
    ) -> Result<Hir<R>, CompileError> {
        let items = sequence
            .items
            .iter()
            .map(|item| self.item(item))
            .collect::<Result<_, _>>()?;
        Ok(Hir::sequence(items))
    }

    /// `atom { postfix }`
    fn item<R: LinkRelation>(
        &mut self,
        item: &ast::Item<'s>,
    ) -> Result<Hir<R>, CompileError> {
        let atom = self.atom(&item.atom)?;
        self.postfixed(atom, &item.postfixes)
    }

    /// A step, a fragment or a group of steps. A step with several links
    /// becomes a choice in list order.
    fn atom<R: LinkRelation>(
        &mut self,
        atom: &ast::Atom<'s>,
    ) -> Result<Hir<R>, CompileError> {
        match atom {
            ast::Atom::Step { links, end } => {
                let steps = self
                    .translator
                    .patterns(links)?
                    .into_iter()
                    .map(|link| Hir::Step { link, end: *end })
                    .collect();
                Ok(Hir::choice(steps))
            }
            ast::Atom::Fragment(name) => self.fragment(name),
            ast::Atom::Group(steps) => self.steps(steps),
        }
    }

    /// `hir` with `postfixes` applied left to right.
    ///
    /// `atom:a*` -> `Repeat(Sequence[atom, Save(a)])`
    /// `atom*:a` -> `Sequence[Repeat(atom), Save(a)]`
    fn postfixed<R: LinkRelation>(
        &mut self,
        hir: Hir<R>,
        postfixes: &[ast::Postfix<'s>],
    ) -> Result<Hir<R>, CompileError> {
        postfixes
            .iter()
            .try_fold(hir, |hir, postfix| match postfix {
                ast::Postfix::Repeat(quantifier) => {
                    Ok(hir.repeated(*quantifier))
                }
                ast::Postfix::Save(name) => {
                    let save = Hir::Save(self.slot(*name)?);
                    Ok(Hir::sequence(vec![hir, save]))
                }
            })
    }

    /// The steps of the fragment `name`, inlined so that the names it
    /// saves belong to this scope.
    fn fragment<R: LinkRelation>(
        &mut self,
        name: &ast::Name<'s>,
    ) -> Result<Hir<R>, CompileError> {
        if self.expanding.contains(&name.text) {
            return Err(self.translator.error(
                name.span,
                HirErrorKind::RecursiveFragment(name.text.to_owned()),
            ));
        }
        let fragment = self.translator.fragment_named(name)?;
        self.expanding.push(name.text);
        let hir = self.steps(&fragment.steps);
        self.expanding.pop();
        hir
    }

    /// The relation after `=>`, whose words `saved` must hold.
    fn output(
        &mut self,
        relation: &ast::Relation<'s>,
        saved: &Saved,
    ) -> Result<Output, CompileError> {
        let name = relation.name;
        let kind =
            RelationKind::from_name(name.text).ok_or_else(|| {
                self.translator.error(
                    name.span,
                    HirErrorKind::UnknownRelation(name.text.to_owned()),
                )
            })?;
        if relation.arguments.len() != kind.arity() {
            return Err(self.translator.error(
                name.span,
                HirErrorKind::ArgumentCount {
                    relation: name.text.to_owned(),
                    expected: kind.arity(),
                },
            ));
        }
        let arguments = relation
            .arguments
            .iter()
            .map(|argument| self.argument(argument, saved))
            .collect::<Result<_, _>>()?;
        Ok(Output {
            kind,
            arguments,
            slots: self.names.count(),
        })
    }

    /// `concept(word)`, where `saved` must hold `word`.
    fn argument(
        &mut self,
        argument: &ast::Argument<'s>,
        saved: &Saved,
    ) -> Result<(ConceptIndex, Slot), CompileError> {
        let concept = self.translator.concept_named(&argument.concept)?;
        let slot = self.slot(argument.word)?;
        if !saved.contains(slot) {
            return Err(self.unsaved(slot, argument.word.span));
        }
        Ok((concept, slot))
    }

    /// What every way through `path` saves after `saved`, or the error
    /// at the first `@name` that may run before its save.
    fn saved_after<R: LinkRelation>(
        &self,
        path: &Hir<R>,
        saved: Saved,
    ) -> Result<Saved, CompileError> {
        saved.after(path).map_err(|slot| {
            let span = self.first_use.get(&slot).copied();
            self.unsaved(slot, span.expect("every `@` use is recorded"))
        })
    }

    /// The slot of `name`.
    fn slot(&mut self, name: ast::Name<'s>) -> Result<Slot, CompileError> {
        self.names.slot(name.text).ok_or_else(|| {
            self.translator.error(
                name.span,
                HirErrorKind::UnknownConceptName {
                    name: name.text.to_owned(),
                    parameter: self.names.name(Slot::PARAMETER).to_owned(),
                },
            )
        })
    }

    /// The error for `slot`, used at `span` before it is saved.
    fn unsaved(&self, slot: Slot, span: Range<usize>) -> CompileError {
        self.translator.error(
            span,
            HirErrorKind::UnsavedName(self.names.name(slot).to_owned()),
        )
    }
}

/// Which names a scope may save.
enum Names<'s> {
    /// A branch's, numbered as they are first seen. A name's index is its
    /// [`Slot`].
    Branch(Vec<&'s str>),
    /// A concept's parameter, `words` and `quantity`, indexed by
    /// [`Slot::PARAMETER`], [`Slot::WORDS`] and [`Slot::QUANTITY`]. A
    /// concept also has no `^`.
    Concept([&'s str; 3]),
}

impl<'s> Names<'s> {
    /// A concept's names, with `parameter` in its slot.
    fn concept(parameter: &'s str) -> Self {
        Self::Concept([parameter, "words", "quantity"])
    }

    /// The slot of `name`, numbering a new branch name, or `None` for a
    /// name a concept can't have.
    fn slot(&mut self, name: &'s str) -> Option<Slot> {
        match self {
            Self::Branch(names) => {
                let index = names
                    .iter()
                    .position(|known| *known == name)
                    .unwrap_or_else(|| {
                        names.push(name);
                        names.len() - 1
                    });
                Some(Slot::new(index))
            }
            Self::Concept(names) => names
                .iter()
                .position(|known| *known == name)
                .map(Slot::new),
        }
    }

    /// The name that `slot` numbers.
    fn name(&self, slot: Slot) -> &'s str {
        match self {
            Self::Branch(names) => names[slot.index()],
            Self::Concept(names) => names[slot.index()],
        }
    }

    /// How many slots the names take.
    fn count(&self) -> u16 {
        match self {
            Self::Branch(names) => Slot::new(names.len()).0,
            Self::Concept(_) => Slot::CONCEPT_SLOTS,
        }
    }
}

impl<R: LinkRelation> Hir<R> {
    /// The parts in order, or the part itself when there is one.
    fn sequence(parts: Vec<Self>) -> Self {
        match <[Self; 1]>::try_from(parts) {
            Ok([part]) => part,
            Err(parts) => Self::Sequence(parts),
        }
    }

    /// The alternatives in order, or the one itself when there is one.
    fn choice(alternatives: Vec<Self>) -> Self {
        match <[Self; 1]>::try_from(alternatives) {
            Ok([alternative]) => alternative,
            Err(alternatives) => Self::Choice(alternatives),
        }
    }

    /// This, repeated as `quantifier` says.
    fn repeated(self, quantifier: ast::Quantifier) -> Self {
        Self::Repeat {
            item: Box::new(self),
            min: quantifier.min,
            max: quantifier.max,
        }
    }
}

impl<'s> ast::Declaration<'s> {
    /// The name it declares.
    fn name(&self) -> ast::Name<'s> {
        match self {
            Self::Rule(rule) => rule.name,
            Self::Concept(concept) => concept.name,
            Self::Fragment(fragment) => fragment.name,
        }
    }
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
