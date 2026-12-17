//! A language's rules, compiled into one program. It is a Thompson NFA
//! written as instructions for a backtracking VM, the way Russ Cox's
//! "Regular Expression Matching: the Virtual Machine Approach" writes one.
//! An instruction runs, then the next one does, unless it is a `Split`,
//! a `Jmp` or an end.

use conceptual_graphs::FoundRelation;
use link_grammar::{Language, LinkRelation, Linkage};

use crate::compiler::{Compile, Instruction, InstructionId, RuleEntry};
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
        rules.as_slice().compile(&mut program);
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

    /// Replaces the instruction at `id`, once its targets are known.
    pub(crate) fn patch(
        &mut self,
        id: InstructionId,
        instruction: Instruction<R>,
    ) {
        self.instructions[id.index()] = instruction;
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
