//! The instructions a [`Program`] is made of, and how the checked HIR
//! turns into them. Each node emits its own through [`Compile`], by
//! compiling the nodes below it.

use conceptual_graphs::ConceptualRelation;
use link_grammar::{LinkRelation, LinkSide};

use crate::Program;
use crate::hir::{
    CallId, Calls, CheckedFile, ConceptCall, ConceptOrigin, ConceptOutput,
    Links, Move, Path, Quantifier, Repeat, Rule, Step, Walk,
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

impl<R: LinkRelation> Program<R> {
    /// Adds `input`'s instructions after the ones already there.
    fn _compile<T: Compile<R> + ?Sized>(&mut self, input: &T) {
        input.compile(self);
    }

    /// A trip's path, then `match`. Returns where it begins.
    fn trip<S: Compile<R>>(&mut self, path: &Path<R, S>) -> InstructionId {
        let entry = self.next_id();
        self._compile(path);
        self.push(Instruction::Match);
        entry
    }

    /// The step, repeated as `quantifier` says.
    ///
    /// `[X].L:a? -> L1: step_or [X].L, L2 ; save a ; L2:`
    /// `[X].L:a* -> L1: step_or [X].L, L2 ; save a ; jmp L1 ; L2:`
    fn repeat<S: Compile<R>>(
        &mut self,
        Repeat {
            step,
            save,
            quantifier,
        }: &Repeat<R, S>,
    ) {
        let step_or = self.next_id();
        self.push(Instruction::StepOr(step.clone(), step_or));
        if let Some(name) = save {
            self._compile(name);
        }
        match quantifier {
            Quantifier::Optional => {}
            Quantifier::Star => {
                self.push(Instruction::Jmp(step_or));
            }
        }
        let end = self.next_id();
        self.set_target(step_or, end);
    }
}

/// A checked part of a rule or a concept, emitted as instructions at the
/// end of a program.
///
/// `[J].R:words -> step J.R ; capture words`
pub(crate) trait Compile<R: LinkRelation> {
    /// Adds this part's instructions after the ones already there.
    fn compile(&self, program: &mut Program<R>);
}

impl<R: LinkRelation, T: Compile<R>> Compile<R> for [T] {
    fn compile(&self, program: &mut Program<R>) {
        self.iter().for_each(|part| program._compile(part));
    }
}

/// The concepts, then the rules, so a rule's entry follows the concepts
/// it calls.
impl<R: LinkRelation> Compile<R> for CheckedFile<R> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.concepts.as_slice());
        program._compile(self.rules.as_slice());
    }
}

/// Each trip once, then the concept's entry. A trip has no `Origin`,
/// because the call gives its word.
impl<R: LinkRelation> Compile<R>
    for Walk<R, ConceptOrigin, ConceptOutput>
{
    fn compile(&self, program: &mut Program<R>) {
        let trips = self
            .trips
            .iter()
            .map(|trip| program.trip(&trip.path))
            .collect();
        program.concepts.push(ConceptEntry { trips });
    }
}

/// Each trip once, then the rule's entry, which keeps the side each trip
/// starts at.
impl<R: LinkRelation> Compile<R> for Rule<R> {
    fn compile(&self, program: &mut Program<R>) {
        let trips = self
            .walk
            .trips
            .iter()
            .map(|trip| RuleTrip {
                side: trip.origin.0,
                entry: program.trip(&trip.path),
            })
            .collect();
        program.rules.push(RuleEntry {
            anchor: self.anchor.clone(),
            trips,
            output: self.output,
        });
    }
}

impl<R: LinkRelation, S: Compile<R>> Compile<R> for Path<R, S> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.0.as_slice());
    }
}

impl<R: LinkRelation, S: Compile<R>> Compile<R> for Move<R, S> {
    fn compile(&self, program: &mut Program<R>) {
        match self {
            Self::Step(step) => {
                program.push(Instruction::Step(step.clone()));
            }
            Self::Save(name) => program._compile(name),
            Self::Repeat(repeat) => program.repeat(repeat),
        }
    }
}

/// A rule's save, one `call` per concept the relation calls on it.
///
/// `:subj` calling noun as call 0 -> `call noun, 0`
impl<R: LinkRelation> Compile<R> for Calls {
    fn compile(&self, program: &mut Program<R>) {
        for &call in &self.0 {
            program.push(Instruction::Call(call));
        }
    }
}

/// A concept's save.
///
/// `:words` -> `capture words`
impl<R: LinkRelation> Compile<R> for ConceptOutput {
    fn compile(&self, program: &mut Program<R>) {
        program.push(Instruction::Capture(*self));
    }
}
