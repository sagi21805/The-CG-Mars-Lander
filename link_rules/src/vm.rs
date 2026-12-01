//! Runs the program over a linkage. A depth-first backtracker tries
//! alternatives in priority order, so the first match it finds is the
//! highest-priority one, and each starting link gives at most one
//! relation.

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use conceptual_graphs::{Concept, Context, FoundRelation};
use link_grammar::{Language, Link, LinkRelation, Linkage, Word};

use crate::hir::{ConceptIndex, Origin, Slot};
use crate::link_pattern::{AnyPattern, LinkPattern};
use crate::nfa::{
    BranchId, Instruction, InstructionId, Program, RuleEntry,
};
use crate::syntax::ast::End;

impl<R: LinkRelation> Program<R> {
    /// The relations the rules find in `linkage`, grouped by rule in file
    /// order, then in link order. A starting link gives the relation of
    /// the first branch that matches from it, if any.
    pub fn relations<'l, L: Language<Relation = R>>(
        &self,
        linkage: &'l Linkage<'l, L>,
    ) -> Vec<FoundRelation<'l, L>> {
        Matcher::new(self, linkage).relations()
    }
}

/// A program applied to one linkage.
struct Matcher<'p, 'l, L: Language> {
    /// The compiled rules.
    program: &'p Program<L::Relation>,
    /// The linkage's links, collected once because every step scans them.
    links: Vec<Link<'l, L>>,
    /// The words by position, because a `Word`'s index is private.
    words: Vec<Word<'l, L>>,
}

impl<'p, 'l, L: Language> Matcher<'p, 'l, L> {
    /// `program`, ready to run over `linkage`.
    fn new(
        program: &'p Program<L::Relation>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        Self {
            program,
            links: linkage.links().collect(),
            words: linkage.words().collect(),
        }
    }

    /// Every rule tried from every link its anchor accepts.
    fn relations(&self) -> Vec<FoundRelation<'l, L>> {
        self.program
            .rules
            .iter()
            .flat_map(|rule| {
                self.links
                    .iter()
                    .filter(|link| rule.anchor.matches_any(link.label()))
                    .filter_map(|link| self.rule_relation(rule, *link))
            })
            .collect()
    }

    /// The relation that `rule` builds when it starts from `link`.
    fn rule_relation(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: Link<'l, L>,
    ) -> Option<FoundRelation<'l, L>> {
        // Every branch begins with an origin, so the first word is a
        // placeholder.
        let start = Position {
            pc: rule.start,
            word: link.left,
            captures: Captures::new(rule.slots),
        };
        let ControlFlow::Break(Ending::Relation(relation)) =
            Walk::new(self, Some(link)).run(start)
        else {
            return None;
        };
        Some(relation)
    }

    /// The relation that the branch `id` builds from `captures`, or `None`
    /// when one of its concepts fails to match.
    fn relation(
        &self,
        id: BranchId,
        captures: &Captures,
    ) -> Option<FoundRelation<'l, L>> {
        let output = self.program.output(id);
        let concepts = output
            .arguments
            .iter()
            .map(|&(concept, slot)| {
                let start = captures
                    .last(slot)
                    .expect("translation checked that the word is saved");
                self.concept(concept, start)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(output.kind.join(concepts))
    }

    /// The first match of the concept at `index`, walking from the word
    /// `parameter`.
    fn concept(
        &self,
        index: ConceptIndex,
        parameter: usize,
    ) -> Option<Concept<'l, L>> {
        let mut captures = Captures::new(Slot::CONCEPT_SLOTS);
        captures.save(Slot::PARAMETER, parameter);
        let at = Position {
            pc: self.program.concept_start(index),
            word: parameter,
            captures,
        };
        let ControlFlow::Break(Ending::Concept(captures)) =
            Walk::new(self, None).run(at)
        else {
            return None;
        };
        Some(Concept {
            words: self.words_in(&captures, Slot::WORDS),
            context: Context {
                quantity: self.words_in(&captures, Slot::QUANTITY),
                ..Context::default()
            },
        })
    }

    /// The words saved to `slot`, in sentence order.
    fn words_in(
        &self,
        captures: &Captures,
        slot: Slot,
    ) -> Vec<Word<'l, L>> {
        captures
            .words(slot)
            .map(|index| self.words[index])
            .collect()
    }

    /// The words that a link matching `pattern` reaches from `word`,
    /// landing on `end`, in linkage order. Landing on the right end means
    /// that `word` is the left end.
    fn reached(
        &self,
        word: usize,
        pattern: LinkPattern<L::Relation>,
        end: End,
    ) -> impl Iterator<Item = usize> {
        self.links.iter().filter_map(move |link| {
            let (from, to) = match end {
                End::Right => (link.left, link.right),
                End::Left => (link.right, link.left),
            };
            (from == word && pattern.matches(link.label())).then_some(to)
        })
    }
}

/// One walk from one starting link or concept word.
struct Walk<'m, 'p, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'p, 'l, L>,
    /// The starting link, for `^.L` and `^.R`. A concept's walk has none,
    /// and translation checks that it never uses `^`.
    anchor: Option<Link<'l, L>>,
    /// The splits on the current path, for the cycle guard.
    splits: Vec<Position>,
}

/// Where a walk stopped. A branch's walk only reaches `Match` and a
/// concept's only `Accept`, so each caller expects one variant.
enum Ending<'l, L: Language> {
    /// A branch matched, and so did the concepts of its relation.
    Relation(FoundRelation<'l, L>),
    /// A concept matched, with its words in the fixed slots.
    Concept(Captures),
}

impl<'m, 'p, 'l, L: Language> Walk<'m, 'p, 'l, L> {
    /// A walk over `matcher`'s linkage from `anchor`.
    fn new(
        matcher: &'m Matcher<'p, 'l, L>,
        anchor: Option<Link<'l, L>>,
    ) -> Self {
        Self {
            matcher,
            anchor,
            splits: Vec::new(),
        }
    }

    /// Breaks with the first ending reached from `at`, or continues when
    /// no path from it ends.
    fn run(&mut self, mut at: Position) -> ControlFlow<Ending<'l, L>> {
        let matcher = self.matcher;
        loop {
            match matcher.program.instruction(at.pc) {
                Instruction::Origin(origin) => {
                    at.word = self.origin_word(*origin, &at.captures);
                    at.pc = at.pc.next();
                }
                Instruction::Save(slot) => {
                    at.captures.save(*slot, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Step { link, end } => {
                    return self.step(&at, *link, *end);
                }
                Instruction::Split(targets) => {
                    return self.split(at, targets);
                }
                // A relation whose concept fails backtracks, as a failed
                // lookahead does, so a later path may still match.
                Instruction::Match(id) => {
                    return match matcher.relation(*id, &at.captures) {
                        Some(relation) => {
                            ControlFlow::Break(Ending::Relation(relation))
                        }
                        None => ControlFlow::Continue(()),
                    };
                }
                Instruction::Accept => {
                    return ControlFlow::Break(Ending::Concept(
                        at.captures,
                    ));
                }
            }
        }
    }

    /// Follows each link from `at` that matches `pattern`, in linkage
    /// order.
    fn step(
        &mut self,
        at: &Position,
        pattern: LinkPattern<L::Relation>,
        end: End,
    ) -> ControlFlow<Ending<'l, L>> {
        let matcher = self.matcher;
        matcher.reached(at.word, pattern, end).try_for_each(|word| {
            self.run(Position {
                pc: at.pc.next(),
                word,
                captures: at.captures.clone(),
            })
        })
    }

    /// Tries each target in order. A path that returns to a split with
    /// nothing changed stops there, which ends every loop, because a
    /// sentence has finitely many words to save.
    fn split(
        &mut self,
        at: Position,
        targets: &[InstructionId],
    ) -> ControlFlow<Ending<'l, L>> {
        if self.splits.contains(&at) {
            return ControlFlow::Continue(());
        }
        self.splits.push(at.clone());
        let flow = targets
            .iter()
            .try_for_each(|&pc| self.run(Position { pc, ..at.clone() }));
        self.splits.pop();
        flow
    }

    /// The word `origin` goes to.
    fn origin_word(&self, origin: Origin, captures: &Captures) -> usize {
        match origin {
            Origin::Anchor(end) => {
                let link = self
                    .anchor
                    .expect("translation keeps `^` out of concepts");
                match end {
                    End::Left => link.left,
                    End::Right => link.right,
                }
            }
            Origin::Saved(slot) => captures
                .last(slot)
                .expect("translation checked that the name is saved"),
        }
    }
}

/// Where one path of the walk stands.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Position {
    /// The next instruction to run.
    pc: InstructionId,
    /// The current word's index in the linkage.
    word: usize,
    /// What this path has saved.
    captures: Captures,
}

/// Every name of one branch or concept along one path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Captures(
    /// One capture per name, indexed by [`Slot`].
    Vec<Capture>,
);

impl Captures {
    /// `slots` names with nothing saved.
    fn new(slots: u16) -> Self {
        Self(vec![Capture::default(); usize::from(slots)])
    }

    /// Saves `word` to `slot`.
    fn save(&mut self, slot: Slot, word: usize) {
        let capture = &mut self.0[slot.index()];
        capture.words.insert(word);
        capture.last = Some(word);
    }

    /// The latest word saved to `slot`, for `@name` and `concept(name)`.
    fn last(&self, slot: Slot) -> Option<usize> {
        self.0[slot.index()].last
    }

    /// Every word saved to `slot`, once each, in sentence order.
    fn words(&self, slot: Slot) -> impl Iterator<Item = usize> {
        self.0[slot.index()].words.iter().copied()
    }
}

/// What one name holds. A set, not a list, because a sentence has
/// finitely many words, which bounds the captures and lets the cycle guard
/// end every walk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Capture {
    /// Every word saved to the name, in sentence order.
    words: BTreeSet<usize>,
    /// The latest word saved.
    last: Option<usize>,
}
