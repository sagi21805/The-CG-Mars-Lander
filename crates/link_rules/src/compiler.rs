//! The instructions a [`Program`] is made of, and how the checked HIR
//! turns into them. Each node emits its own through [`Compile`], by
//! compiling the nodes below it.

use conceptual_graphs::ConceptualRelation;
use link_grammar::{LinkRelation, LinkSide};

use crate::Program;
use crate::hir::{
    ConceptCall, ConceptOrigin, ConceptOutput, File, Links, Move, Path,
    Quantifier, Repeat, Rule, RuleIndex, Slot, Step, Walk, Words,
};

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Links<R>,
    /// The rules this rule gives way to.
    pub unless: Vec<RuleIndex>,
    /// Each trip, in written order.
    pub trips: Vec<RuleTrip>,
    /// The relation the rule builds once its trips match, with the call
    /// whose words make each field's concept.
    pub output: ConceptualRelation<ConceptCall>,
    /// How many words the trips save.
    pub slots: usize,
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
    /// Goes on when the current word is one of these, or ends the walk
    /// without a match.
    Test(Words),
    /// Keeps the current word in a slot of the rule.
    Save(Slot),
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
        let entry = self.end();
        self._compile(path);
        self.push(Instruction::Match);
        entry
    }

    /// The step, repeated as `quantifier` says.
    ///
    /// `[X].L:a? -> L1: step_or [X].L, L2 ; save a ; L2:`
    /// `[X].L:a* -> L1: step_or [X].L, L2 ; save a ; jmp L1 ; L2:`
    /// `[X].L:a+ -> step [X].L ; save a ; ` then the `*` layout
    fn repeat<S: Compile<R>>(
        &mut self,
        Repeat {
            step,
            save,
            quantifier,
        }: &Repeat<R, S>,
    ) {
        match quantifier {
            Quantifier::Optional => {
                let step_or = self.step_or(step, save.as_ref());
                self.patch(step_or);
            }
            Quantifier::Star => self.star(step, save.as_ref()),
            Quantifier::Plus => {
                self.once(step, save.as_ref());
                self.star(step, save.as_ref());
            }
        }
    }

    /// The step, which ends the walk when no link matches, then the save.
    fn once<S: Compile<R>>(&mut self, step: &Step<R>, save: Option<&S>) {
        self.push(Instruction::Step(step.clone()));
        if let Some(name) = save {
            self._compile(name);
        }
    }

    /// The step, taken again while a link matches, then the save.
    fn star<S: Compile<R>>(&mut self, step: &Step<R>, save: Option<&S>) {
        let step_or = self.step_or(step, save);
        self.push(Instruction::Jmp(step_or));
        self.patch(step_or);
    }

    /// A `StepOr` and the save after it, which the caller patches to
    /// continue past them.
    fn step_or<S: Compile<R>>(
        &mut self,
        step: &Step<R>,
        save: Option<&S>,
    ) -> InstructionId {
        let step_or =
            self.push(Instruction::StepOr(step.clone(), self.end()));
        if let Some(name) = save {
            self._compile(name);
        }
        step_or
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
impl<R: LinkRelation> Compile<R> for File<R> {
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
            unless: self.unless.clone(),
            trips,
            output: self.output,
            slots: self.slots,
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
            Self::Test(words) => {
                program.push(Instruction::Test(words.clone()));
            }
            Self::Repeat(repeat) => program.repeat(repeat),
        }
    }
}

/// A rule's save.
///
/// `:subj` in slot 0 -> `save 0`
impl<R: LinkRelation> Compile<R> for Slot {
    fn compile(&self, program: &mut Program<R>) {
        program.push(Instruction::Save(*self));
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
