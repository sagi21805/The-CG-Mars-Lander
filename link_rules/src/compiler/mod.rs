//! Turns the checked HIR into a [`Program`]'s instructions. Each node
//! emits its own through [`Compile`], by compiling the nodes below it.

mod instruction;

use link_grammar::LinkRelation;

use crate::Program;
use crate::hir::{
    AnchorOrigin, CheckedFile, ConceptOrigin, ConceptOutput, Move, Path,
    Quantifier, Repeat, Rule, Slot, Trip, Walk,
};
pub(crate) use instruction::{
    ConceptEntry, Instruction, InstructionId, RuleEntry, SaveTarget,
};

impl<R: LinkRelation> Program<R> {
    /// Adds `input`'s instructions after the ones already there.
    fn _compile<T: Compile<R> + ?Sized>(&mut self, input: &T) {
        input.compile(self);
    }

    /// A trip's path, then `match`. Returns where it begins.
    fn trip<S: SaveTarget>(&mut self, path: &Path<R, S>) -> InstructionId {
        let entry = self.next_id();
        self._compile(path);
        self.push(Instruction::Match);
        entry
    }

    /// The step, repeated as `quantifier` says.
    ///
    /// `[X].L:a? -> L1: step_or [X].L, L2 ; save a ; L2:`
    /// `[X].L:a* -> L1: step_or [X].L, L2 ; save a ; jmp L1 ; L2:`
    fn repeat<S: SaveTarget>(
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
            self.push(name.save());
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

/// A checked part of a rule, emitted as instructions at the end of a
/// program.
///
/// `[O] ; @x -> step O.R ; save 0`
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

/// `walk ; match`, then the rule's entry, which keeps the concept each
/// field calls. The matcher runs the calls after the walk, so every
/// `Save` runs before a call reads its slot.
impl<R: LinkRelation> Compile<R> for Rule<R> {
    fn compile(&self, program: &mut Program<R>) {
        let start = program.next_id();
        program._compile(&self.walk);
        program.push(Instruction::Match);
        program.rules.push(RuleEntry {
            anchor: self.anchor.clone(),
            start,
            slots: self.slots,
            calls: self.relation,
        });
    }
}

impl<R: LinkRelation> Compile<R> for Walk<R, AnchorOrigin, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.trips.as_slice());
    }
}

/// The origin's slot, then the path.
///
/// `^.L:subj` -> `origin 0 ; save 2`
impl<R: LinkRelation> Compile<R> for Trip<R, AnchorOrigin, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program.push(Instruction::Origin(self.origin.into()));
        program._compile(&self.path);
    }
}

impl<R: LinkRelation, S: SaveTarget> Compile<R> for Path<R, S> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.0.as_slice());
    }
}

impl<R: LinkRelation, S: SaveTarget> Compile<R> for Move<R, S> {
    fn compile(&self, program: &mut Program<R>) {
        match self {
            Self::Step(step) => {
                program.push(Instruction::Step(step.clone()));
            }
            Self::Save(name) => {
                program.push(name.save());
            }
            Self::Repeat(repeat) => program.repeat(repeat),
        }
    }
}
