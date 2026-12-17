//! The instructions a program is made of, and what the matcher needs to
//! start each rule and each concept.

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

use crate::hir::{
    CallId, ConceptCall, ConceptOutput, LinkSide, Links, Step,
};

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Links<R>,
    /// Each trip, in written order.
    pub trips: Vec<RuleTrip>,
    /// The relation the rule builds once its trips match, with the call
    /// whose words make each field's concept.
    pub output: ConceptualRelation<CallId>,
}

/// Where one of a rule's trips begins.
///
/// `^.R:obj->[J].R` -> the right side, and the trip's first instruction
#[derive(Debug)]
pub(crate) struct RuleTrip {
    /// The side of the starting link the trip starts at.
    pub side: LinkSide,
    /// The trip's first instruction.
    pub entry: InstructionId,
}

/// Where each of a concept's trips begins. Every trip starts at the word
/// the call gives.
#[derive(Debug)]
pub(crate) struct ConceptEntry {
    /// Each trip's first instruction, in written order.
    pub trips: Vec<InstructionId>,
}

/// One instruction of the program.
///
/// Every loop is a `StepOr` whose step lands on one side, so each pass
/// moves the walk to a new word and every walk ends. A pass that rewrites
/// the program must keep this.
#[derive(Debug)]
pub(crate) enum Instruction<R: LinkRelation> {
    /// Follows the first link that matches, or ends the walk without a
    /// match.
    Step(Step<R>),
    /// Follows the first link that matches, or continues at the target.
    StepOr(Step<R>, InstructionId),
    /// Walks a concept from the current word, and continues from the same
    /// word.
    Call(ConceptCall),
    /// Adds the current word to an output of the concept call that is
    /// running.
    Capture(ConceptOutput),
    /// Continues at another instruction.
    Jmp(InstructionId),
    /// The trip, a rule's or a concept's, succeeded.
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
