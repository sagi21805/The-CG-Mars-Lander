//! One rule's trips from one starting link, the words they save, and the
//! words each concept call collects from them.

use std::collections::BTreeSet;
use std::mem;

use link_grammar::Language;

use super::Matcher;
use super::linkage_graph::{LinkId, WordIndex};
use crate::compiler::{Instruction, InstructionId};
use crate::hir::{ConceptCall, ConceptOutput};

/// One rule's trips from one starting link. Every step follows the first
/// link that matches, so the walk never goes back. At a list it becomes
/// one walk for each member.
#[derive(Clone)]
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The word in each of the rule's slots, once the trips save it.
    saved: Vec<Option<WordIndex>>,
    /// The starting link, then the links the steps followed, in order.
    pub(super) crossed: Vec<LinkId>,
    /// The words the concept call that is running has collected.
    words: ConceptWords,
    /// The words of each concept call that has finished, in call order.
    pub(super) concepts: Vec<ConceptWords>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk from the link `start` over `matcher`'s linkage, for a rule
    /// that saves `slots` words.
    pub(super) fn new(
        matcher: &'m Matcher<'l, L>,
        start: LinkId,
        slots: usize,
    ) -> Self {
        Self {
            matcher,
            saved: vec![None; slots],
            crossed: vec![start],
            words: ConceptWords::default(),
            concepts: Vec::new(),
        }
    }

    /// Runs from `at`, and gives every walk that gets to `match`. There
    /// is none when a step finds no link or a test fails, and one for each
    /// member when a step leads to a list.
    pub(super) fn run(mut self, mut at: Position) -> Vec<Self> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Step(step) => {
                    match self.matcher.reached(at.word, step)[..] {
                        [] => return Vec::new(),
                        [reached] => at = self.follow(at, reached),
                        ref members => return self.split(at, members),
                    }
                }
                Instruction::StepOr(step, otherwise) => {
                    match self.matcher.reached(at.word, step)[..] {
                        [] => at.pc = *otherwise,
                        [reached] => at = self.follow(at, reached),
                        ref members => return self.split(at, members),
                    }
                }
                Instruction::Test(words) => {
                    let word =
                        self.matcher.graph.word(at.word).word.text();
                    if !words.0.iter().any(|accepted| accepted == word) {
                        return Vec::new();
                    }
                    at.pc = at.pc.next();
                }
                Instruction::Save(slot) => {
                    self.saved[slot.index()] = Some(at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Capture(output) => {
                    self.words.add(*output, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Match => return vec![self],
            }
        }
    }

    /// Crosses the link of `reached`, and gives the position after the
    /// step at `at`.
    fn follow(
        &mut self,
        at: Position,
        (link, word): (LinkId, WordIndex),
    ) -> Position {
        self.crossed.push(link);
        Position {
            pc: at.pc.next(),
            word,
        }
    }

    /// Runs one walk on from each of `members`, which the step at `at`
    /// reached, and gives all of those that get to `match`.
    fn split(
        &self,
        at: Position,
        members: &[(LinkId, WordIndex)],
    ) -> Vec<Self> {
        members
            .iter()
            .flat_map(|&member| {
                let mut walk = self.clone();
                let next = walk.follow(at, member);
                walk.run(next)
            })
            .collect()
    }

    /// The walk with the words `call` collects from its saved word, once
    /// the rule's trips have matched. There is none when one of the
    /// concept's trips stops at a step, and several when one crosses a
    /// list. Concepts don't call concepts, so this runs one level below
    /// the rule's trips.
    pub(super) fn call(self, call: ConceptCall) -> Vec<Self> {
        let word = self.saved[call.slot.index()].expect(
            "the trips matched, and each name the relation reads is \
             saved once on every path",
        );
        let concept = &self.matcher.program.concepts[call.concept.index()];
        let mut walks = vec![self];
        for &pc in &concept.trips {
            let at = Position { pc, word };
            walks =
                walks.into_iter().flat_map(|walk| walk.run(at)).collect();
        }
        for walk in &mut walks {
            let words = mem::take(&mut walk.words);
            walk.concepts.push(words);
        }
        walks
    }
}

/// Where the walk stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Position {
    /// The next instruction to run.
    pub(super) pc: InstructionId,
    /// The current word.
    pub(super) word: WordIndex,
}

/// The words one concept call added to each output, once each, in
/// sentence order.
#[derive(Debug, Clone, Default)]
pub(super) struct ConceptWords {
    /// The words saved to `words`.
    pub(super) words: BTreeSet<WordIndex>,
    /// The words saved to `quantity`.
    pub(super) quantity: BTreeSet<WordIndex>,
}

impl ConceptWords {
    /// Adds `word` to `output`.
    pub(super) fn add(&mut self, output: ConceptOutput, word: WordIndex) {
        match output {
            ConceptOutput::Words => self.words.insert(word),
            ConceptOutput::Quantity => self.quantity.insert(word),
        };
    }
}
