//! One rule's trips from one starting link, the words they save, and the
//! words each concept call collects from them.

use std::collections::BTreeSet;

use link_grammar::Language;

use super::Matcher;
use super::linkage_graph::WordIndex;
use crate::compiler::{Instruction, InstructionId};
use crate::hir::{ConceptCall, ConceptOutput};

/// One rule's trips from one starting link. Every step follows the first
/// link that matches, so the walk never goes back.
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The word in each of the rule's slots, once the trips save it.
    saved: Vec<Option<WordIndex>>,
    /// The words of the concept call that is running.
    building: Option<ConceptWords>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk over `matcher`'s linkage of a rule that saves `slots`
    /// words.
    pub(super) fn new(matcher: &'m Matcher<'l, L>, slots: usize) -> Self {
        Self {
            matcher,
            saved: vec![None; slots],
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
                Instruction::Save(slot) => {
                    self.saved[slot.index()] = Some(at.word);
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

    /// The words `call` collects from its saved word, once the rule's
    /// trips have matched, or `None` when one of its concept's trips stops
    /// at a step. Concepts don't call concepts, so this runs one level
    /// below the rule's trips.
    pub(super) fn call(
        &mut self,
        call: ConceptCall,
    ) -> Option<ConceptWords> {
        let word = self.saved[call.slot.index()].expect(
            "the trips matched, and each name the relation reads is \
             saved once on every path",
        );
        let program = self.matcher.program;
        self.building = Some(ConceptWords::default());
        for &pc in &program.concepts[call.concept.index()].trips {
            self.run(Position { pc, word })?;
        }
        self.building.take()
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
