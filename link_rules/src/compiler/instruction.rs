//! The instructions a program is made of, and what the matcher needs to
//! start each rule and each concept.

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

use crate::hir::{ConceptCall, ConceptOutput, Links, Slot, Step};

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Links<R>,
    /// The first instruction.
    pub start: InstructionId,
    /// How many slots the walk uses, the anchor's included.
    pub slots: u16,
    /// The relation the rule builds once its walk matches, with the
    /// concept each field calls.
    pub calls: ConceptualRelation<ConceptCall>,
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
    /// Goes to the word in a slot, without following a link. The walk
    /// fills `^.L` and `^.R` before it starts.
    Origin(Slot),
    /// Follows the first link that matches, or ends the walk without a
    /// match.
    Step(Step<R>),
    /// Follows the first link that matches, or continues at the target.
    StepOr(Step<R>, InstructionId),
    /// Puts the current word in a rule's slot, replacing what it held.
    /// Every `Save` runs before an `Origin` reads its slot. A pass must
    /// keep this.
    Save(Slot),
    /// Adds the current word to an output of the concept call that is
    /// running.
    Capture(ConceptOutput),
    /// Continues at another instruction.
    Jmp(InstructionId),
    /// The rule's walk, or one of a concept's trips, succeeded.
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

/// A name a path saves to, as the instruction that saves it.
pub(crate) trait SaveTarget: Copy {
    /// The instruction that saves the current word to this name.
    fn save<R: LinkRelation>(self) -> Instruction<R>;
}

impl SaveTarget for Slot {
    fn save<R: LinkRelation>(self) -> Instruction<R> {
        Instruction::Save(self)
    }
}

impl SaveTarget for ConceptOutput {
    fn save<R: LinkRelation>(self) -> Instruction<R> {
        Instruction::Capture(self)
    }
}
