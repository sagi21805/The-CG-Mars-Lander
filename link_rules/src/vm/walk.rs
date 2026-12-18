//! One rule's trips from one starting link, and the words each concept
//! call collects.

use std::collections::BTreeSet;

use link_grammar::Language;

use super::Matcher;
use super::linkage_graph::WordIndex;
use crate::compiler::{Instruction, InstructionId};
use crate::hir::{CallId, ConceptIndex, ConceptOutput};

/// One rule's trips from one starting link. Every step follows the first
/// link that matches, so the walk never goes back.
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// Each call's words, by [`CallId`], once it has run.
    found: Vec<Option<ConceptWords>>,
    /// The words of the concept call that is running.
    building: Option<ConceptWords>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk over `matcher`'s linkage of a rule that makes `calls`
    /// calls.
    pub(super) fn new(matcher: &'m Matcher<'l, L>, calls: usize) -> Self {
        Self {
            matcher,
            found: (0..calls).map(|_| None).collect(),
            building: None,
        }
    }

    /// Runs from `at` to `match`, or `None` when a step finds no link.
    pub(super) fn run(&mut self, mut at: Position) -> Option<()> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Step(step) => {
                    at.word = self.matcher.first_reached(at.word, step)?;
                    at.pc = at.pc.next();
                }
                Instruction::StepOr(step, otherwise) => {
                    match self.matcher.first_reached(at.word, step) {
                        Some(word) => {
                            at = Position {
                                pc: at.pc.next(),
                                word,
                            }
                        }
                        None => at.pc = *otherwise,
                    }
                }
                Instruction::Call(call) => {
                    let words = self.call(call.concept, at.word)?;
                    self.found[call.id.index()] = Some(words);
                    at.pc = at.pc.next();
                }
                Instruction::Capture(output) => {
                    self.building
                        .as_mut()
                        .expect("only a concept's trips capture")
                        .add(*output, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Match => return Some(()),
            }
        }
    }

    /// The words `concept` collects from `word`, or `None` when one of its
    /// trips stops at a step. Concepts don't call concepts, so this runs
    /// one level below the rule's trip.
    fn call(
        &mut self,
        concept: ConceptIndex,
        word: WordIndex,
    ) -> Option<ConceptWords> {
        let program = self.matcher.program;
        self.building = Some(ConceptWords::default());
        for &pc in &program.concepts[concept.index()].trips {
            self.run(Position { pc, word })?;
        }
        self.building.take()
    }

    /// The words `call` collected, once the rule's trips have matched.
    pub(super) fn take(&mut self, call: CallId) -> ConceptWords {
        self.found[call.index()].take().expect(
            "every call ran, because each name the relation reads is \
             saved once on every path",
        )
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
#[derive(Debug, Default)]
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
