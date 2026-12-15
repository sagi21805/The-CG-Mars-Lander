//! The program every rule compiles into. It is a Thompson NFA
//! written as instructions for a backtracking VM, the way Russ Cox's
//! "Regular Expression Matching: the Virtual Machine Approach" writes one.
//! An instruction runs, then the next one does, unless it is a `Split`,
//! a `Jmp` or an end. Each node of the checked HIR emits its own
//! instructions through [`Compile`], by compiling the nodes below it.

use conceptual_graphs::ConceptualRelation;
use link_grammar::LinkRelation;

use crate::ast::File;
use crate::error::CompileError;
use crate::hir::{
    ConceptCall, ConceptSlots, Move, Origin, Path, Quantifier, Repeat,
    Rule, Slot, Step, Trip, Walk,
};
use crate::link_pattern::Links;
use crate::lower::Lowering;
use crate::parse::ParseStream;

/// A language's rules, compiled into one program.
///
/// ```ignore
/// let program = Program::<Relation>::compile(source)?;
/// let relations = program.relations(&linkage);
/// ```
#[derive(Debug)]
pub struct Program<R: LinkRelation> {
    /// Every rule, one after the other.
    instructions: Vec<Instruction<R>>,
    /// Where each rule begins, in file order.
    pub(crate) rules: Vec<RuleEntry<R>>,
}

impl<R: LinkRelation> Program<R> {
    /// The program for the rules in `source`, or the first error in them.
    /// It parses the file, lowers it into the checked HIR, then emits each
    /// rule forwards, filling in a `Split` or a `Jmp` once it knows the
    /// target.
    pub fn compile(source: &str) -> Result<Self, CompileError> {
        let rules = ParseStream::new(source)
            .parse::<File<R>>()
            .and_then(|file| Lowering::new().file(file))
            .map_err(|error| CompileError::new(source, error))?;
        let mut program = Self {
            instructions: Vec::new(),
            rules: Vec::new(),
        };
        program._compile(rules.as_slice());
        // An optimisation pass would go here, as `program.optimise()`.
        Ok(program)
    }

    /// Adds `input`'s instructions after the ones already there.
    fn _compile<T: Compile<R> + ?Sized>(&mut self, input: &T) {
        input.compile(self);
    }

    /// The instruction at `id`.
    pub(crate) fn instruction(
        &self,
        id: InstructionId,
    ) -> &Instruction<R> {
        &self.instructions[id.index()]
    }

    /// The id the next instruction will get.
    fn next_id(&self) -> InstructionId {
        InstructionId(u32::try_from(self.instructions.len()).expect(
            "a rules file compiles to fewer than 2^32 instructions",
        ))
    }

    /// Adds `instruction` and returns its id.
    fn push(&mut self, instruction: Instruction<R>) -> InstructionId {
        let id = self.next_id();
        self.instructions.push(instruction);
        id
    }

    /// Replaces the instruction at `id`, once its targets are known.
    fn patch(&mut self, id: InstructionId, instruction: Instruction<R>) {
        self.instructions[id.index()] = instruction;
    }

    /// Adds a `Split` whose targets `patch` fills in once they are known.
    fn push_split(&mut self) -> InstructionId {
        let id = self.next_id();
        self.push(Instruction::Split(id, id))
    }

    /// The path, repeated as `quantifier` says. Every repetition is
    /// greedy, so the path comes before the way past it.
    fn repeat(&mut self, Repeat { path, quantifier }: &Repeat<R, Slot>) {
        match quantifier {
            Quantifier::Optional => self.optional(path),
            Quantifier::Star => self.star(path),
            Quantifier::Plus => self.plus(path),
        }
    }

    /// `x? -> split L1, L2 ; L1: x ; L2:`
    fn optional(&mut self, path: &Path<R, Slot>) {
        let split = self.push_split();
        self._compile(path);
        let end = self.next_id();
        self.patch(split, Instruction::Split(split.next(), end));
    }

    /// `x* -> L1: split L2, L3 ; L2: x ; jmp L1 ; L3:`
    fn star(&mut self, path: &Path<R, Slot>) {
        let split = self.push_split();
        self._compile(path);
        self.push(Instruction::Jmp(split));
        let end = self.next_id();
        self.patch(split, Instruction::Split(split.next(), end));
    }

    /// `x+ -> L1: x ; split L1, L2 ; L2:`
    fn plus(&mut self, path: &Path<R, Slot>) {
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

/// `walk ; concept1 ; concept2 ; match`, then the rule's entry.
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
            output: self.relation.as_ref().map(|call| call.slots),
        });
    }
}

/// The concept's walk. The rule's `Output` reads its slots.
impl<R: LinkRelation> Compile<R> for ConceptCall<R> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(&self.walk);
    }
}

impl<R: LinkRelation> Compile<R> for Walk<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.trips.as_slice());
    }
}

/// The origin, then the path.
impl<R: LinkRelation> Compile<R> for Trip<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program.push(Instruction::Origin(self.origin));
        program._compile(&self.path);
    }
}

impl<R: LinkRelation> Compile<R> for Path<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program._compile(self.0.as_slice());
    }
}

impl<R: LinkRelation> Compile<R> for Move<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        match self {
            Self::Step(step) => {
                program.push(Instruction::Step(step.clone()));
            }
            Self::Save(slot) => {
                program.push(Instruction::Save(*slot));
            }
            Self::Repeat(repeat) => program.repeat(repeat),
        }
    }
}

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Links<R>,
    /// The first instruction.
    pub start: InstructionId,
    /// How many names the rule saves, to size the captures.
    pub slots: u16,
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
    /// Goes to a word without following a link.
    Origin(Origin<Slot>),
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

/// A position in [`Program`]'s instructions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct InstructionId(u32);

impl InstructionId {
    /// The instruction after this one.
    pub(crate) fn next(self) -> Self { Self(self.0 + 1) }

    /// The position in the instruction table.
    fn index(self) -> usize {
        usize::try_from(self.0).expect("a `u32` fits in a `usize`")
    }
}
