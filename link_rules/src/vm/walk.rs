//! One walk from one starting link.

use super::Matcher;
use super::concept_words::ConceptWords;
use super::linkage_graph::{LinkNode, WordIndex};
use crate::compiler::{Instruction, InstructionId, RuleEntry};
use crate::hir::{ConceptCall, LinkSide, Slot};
use link_grammar::Language;

/// One walk from one starting link. Every step follows the first link
/// that matches, so the walk never goes back.
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The word in each of the rule's slots.
    slots: Vec<Option<WordIndex>>,
    /// The words of the concept call that is running.
    building: Option<ConceptWords>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk of `rule` over `matcher`'s linkage from `link`, with the
    /// link's sides in their slots.
    pub(super) fn new(
        matcher: &'m Matcher<'l, L>,
        rule: &RuleEntry<L::Relation>,
        link: &LinkNode<L::Relation>,
    ) -> Self {
        let mut slots = vec![None; usize::from(rule.slots)];
        for side in [LinkSide::Left, LinkSide::Right] {
            slots[Slot::anchor(side).index()] = Some(link.word(side));
        }
        Self {
            matcher,
            slots,
            building: None,
        }
    }

    /// Runs from `at` to `match`, or `None` when a step finds no link.
    pub(super) fn run(&mut self, mut at: Position) -> Option<()> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Origin(slot) => {
                    at.word = self.slots[slot.index()]
                        .expect("a slot is saved before it is read");
                    at.pc = at.pc.next();
                }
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
                    self.slots[slot.index()] = Some(at.word);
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

    /// The words `call`'s concept collects from its saved word, or `None`
    /// when one of its trips stops at a step.
    pub(super) fn call(
        &mut self,
        call: ConceptCall,
    ) -> Option<ConceptWords> {
        let word = self.slots[call.word.index()]
            .expect("a slot is saved before it is read");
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
