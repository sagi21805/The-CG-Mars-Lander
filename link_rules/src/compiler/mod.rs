//! Turns the checked HIR into a [`Program`]'s instructions. Each node
//! emits its own through [`Compile`], by compiling the nodes below it.

mod instruction;

use link_grammar::LinkRelation;

use crate::Program;
use crate::hir::{
    Calls, CheckedFile, ConceptOrigin, ConceptOutput, Move, Path,
    Quantifier, Repeat, Rule, Walk,
};
pub(crate) use instruction::{
    ConceptEntry, Instruction, InstructionId, RuleEntry, RuleTrip,
};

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
