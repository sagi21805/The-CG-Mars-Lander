//! Turns the checked HIR into a [`Program`]'s instructions. Each node
//! emits its own through [`Compile`], by compiling the nodes below it.

mod instruction;

use link_grammar::LinkRelation;

use crate::Program;
use crate::hir::{
    ConceptCall, Move, Path, Quantifier, Repeat, Rule, Slot, Trip, Walk,
};
pub(crate) use instruction::{
    Instruction, InstructionId, RuleEntry, SaveTarget,
};

impl<R: LinkRelation> Program<R> {
    /// Adds `input`'s instructions after the ones already there.
    fn _compile<T: Compile<R> + ?Sized>(&mut self, input: &T) {
        input.compile(self);
    }

    /// Adds a `Split` whose targets `patch` fills in once they are known.
    fn push_split(&mut self) -> InstructionId {
        let id = self.next_id();
        self.push(Instruction::Split(id, id))
    }

    /// The path, repeated as `quantifier` says. Every repetition is
    /// greedy, so the path comes before the way past it.
    fn repeat<S: SaveTarget>(
        &mut self,
        Repeat { path, quantifier }: &Repeat<R, S>,
    ) {
        match quantifier {
            Quantifier::Optional => self.optional(path),
            Quantifier::Star => self.star(path),
            Quantifier::Plus => self.plus(path),
        }
    }

    /// `x? -> split L1, L2 ; L1: x ; L2:`
    fn optional<S: SaveTarget>(&mut self, path: &Path<R, S>) {
        let split = self.push_split();
        self._compile(path);
        let end = self.next_id();
        self.patch(split, Instruction::Split(split.next(), end));
    }

    /// `x* -> L1: split L2, L3 ; L2: x ; jmp L1 ; L3:`
    fn star<S: SaveTarget>(&mut self, path: &Path<R, S>) {
        let split = self.push_split();
        self._compile(path);
        self.push(Instruction::Jmp(split));
        let end = self.next_id();
        self.patch(split, Instruction::Split(split.next(), end));
    }

    /// `x+ -> L1: x ; split L1, L2 ; L2:`
    fn plus<S: SaveTarget>(&mut self, path: &Path<R, S>) {
        let start = self.next_id();
        self._compile(path);
        let split = self.next_id();
        self.push(Instruction::Split(start, split.next()));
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

/// `walk ; concept1 ; concept2 ; match`, then the rule's entry. The
/// walk comes first, so every `Save` runs before a concept's `Origin`
/// reads its slot.
impl<R: LinkRelation> Compile<R> for Rule<R> {
    fn compile(&self, program: &mut Program<R>) {
        let start = program.next_id();
        program._compile(&self.walk);
        self.relation
            .arguments()
            .into_iter()
            .for_each(|call| program._compile(call));
        program.push(Instruction::Match);
        program.rules.push(RuleEntry {
            anchor: self.anchor.clone(),
            start,
            slots: self.slots,
            output: self.relation.as_ref().map(|call| call.id),
        });
    }
}

/// The concept's walk. The rule's entry reads its captures by its id.
impl<R: LinkRelation> Compile<R> for ConceptCall<R> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(&self.walk);
    }
}

impl<R: LinkRelation, O: Into<Slot> + Copy, S: SaveTarget> Compile<R>
    for Walk<R, O, S>
{
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.trips.as_slice());
    }
}

/// The origin's slot, then the path.
impl<R: LinkRelation, O: Into<Slot> + Copy, S: SaveTarget> Compile<R>
    for Trip<R, O, S>
{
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
