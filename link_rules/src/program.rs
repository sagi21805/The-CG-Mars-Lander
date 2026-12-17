//! A language's rules, compiled into one deterministic program, written
//! as instructions for a VM the way Russ Cox's "Regular Expression
//! Matching: the Virtual Machine Approach" writes one. An instruction
//! runs, then the next one does, unless it is a `StepOr` whose step finds
//! no link, a `Jmp` or an end.

use conceptual_graphs::FoundRelation;
use link_grammar::{Language, LinkRelation, Linkage};

use crate::compiler::{
    Compile, ConceptEntry, Instruction, InstructionId, RuleEntry,
};
use crate::error::CompileError;
use crate::lower::Lowering;
use crate::syntax::{File, ParseStream};
use crate::vm::Matcher;

/// A language's rules, compiled into one program.
///
/// ```ignore
/// let program = Program::<Relation>::compile(source)?;
/// let relations = program.relations(&linkage);
/// ```
#[derive(Debug)]
pub struct Program<R: LinkRelation> {
    /// Every concept's trips, then every rule, one after the other.
    instructions: Vec<Instruction<R>>,
    /// Where each concept's trips begin, by
    /// [`ConceptIndex`](crate::hir::ConceptIndex).
    pub(crate) concepts: Vec<ConceptEntry>,
    /// Where each rule begins, in file order.
    pub(crate) rules: Vec<RuleEntry<R>>,
}

impl<R: LinkRelation> Program<R> {
    /// The program for the rules in `source`, or the first error in them.
    /// It parses the file, lowers it into the checked HIR, then emits each
    /// concept and rule forwards, setting a `StepOr`'s target once it is
    /// known.
    pub fn compile(source: &str) -> Result<Self, CompileError> {
        let file = ParseStream::new(source)
            .parse::<File<R>>()
            .and_then(|file| Lowering::new().file(file))
            .map_err(|error| CompileError::new(source, error))?;
        let mut program = Self {
            instructions: Vec::new(),
            concepts: Vec::new(),
            rules: Vec::new(),
        };
        file.compile(&mut program);
        // An optimisation pass would go here, as `program.optimise()`.
        Ok(program)
    }

    /// The instruction at `id`.
    pub(crate) fn instruction(
        &self,
        id: InstructionId,
    ) -> &Instruction<R> {
        &self.instructions[id.index()]
    }

    /// The id the next instruction will get.
    pub(crate) fn next_id(&self) -> InstructionId {
        InstructionId::new(self.instructions.len())
    }

    /// Adds `instruction` and returns its id.
    pub(crate) fn push(
        &mut self,
        instruction: Instruction<R>,
    ) -> InstructionId {
        let id = self.next_id();
        self.instructions.push(instruction);
        id
    }

    /// Points the `StepOr` at `id` to `target`, once it is known.
    pub(crate) fn set_target(
        &mut self,
        id: InstructionId,
        target: InstructionId,
    ) {
        let Instruction::StepOr(_, otherwise) =
            &mut self.instructions[id.index()]
        else {
            unreachable!("only a `StepOr` has its target set later");
        };
        *otherwise = target;
    }

    /// The relations the rules find in `linkage`, grouped by rule in file
    /// order, then in link order. A starting link gives the rule's
    /// relation when the rule's walk matches from it.
    pub fn relations<'l, L: Language<Relation = R>>(
        &'static self,
        linkage: &'l Linkage<'l, L>,
    ) -> Vec<FoundRelation<'l, L>> {
        Matcher::new(self, linkage).relations()
    }
}
