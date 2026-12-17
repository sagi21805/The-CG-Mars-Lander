//! The instructions a program is made of, and what the matcher needs to
//! start each rule.

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

use crate::hir::{ConceptSlots, Links, Slot, Step};

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Links<R>,
    /// The first instruction.
    pub start: InstructionId,
    /// The relation the rule builds once its walk matches, with where
    /// each field's concept left its words.
    pub output: ConceptualRelation<ConceptSlots>,
}

/// One instruction of the program.
///
/// Every loop takes a step, and all its steps land on one side, so each
/// pass moves the walk to a new word and every walk ends. A pass that
/// rewrites the program must keep this.
#[derive(Debug)]
pub(crate) enum Instruction<R: LinkRelation> {
    /// Goes to the latest word saved to a slot, without following a link.
    /// The walk saves `^.L` and `^.R` before it starts.
    Origin(Slot),
    /// Follows one link.
    Step(Step<R>),
    /// Saves the current word.
    Save(Slot),
    /// Tries the first target, then the second if it fails.
    Split(InstructionId, InstructionId),
    /// Continues at another instruction.
    Jmp(InstructionId),
    /// The rule's walk succeeded, its concepts' walks included.
    Match,
}

/// A position in [`Program`](crate::Program)'s instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct InstructionId(u32);

impl InstructionId {
    /// The id of the instruction at `index`.
    pub(crate) fn new(index: usize) -> Self {
        Self(u32::try_from(index).expect(
            "a rules file compiles to fewer than 2^32 instructions",
        ))
    }

    /// The instruction after this one.
    pub(crate) fn next(self) -> Self { Self(self.0 + 1) }

    /// The position in the instruction table.
    pub(crate) fn index(self) -> usize {
        usize::try_from(self.0).expect("a `u32` fits in a `usize`")
    }
}
