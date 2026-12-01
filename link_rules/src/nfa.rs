//! The program every rule and concept compiles into. It is a Thompson NFA
//! written as instructions for a backtracking VM, the way Russ Cox's
//! "Regular Expression Matching: the Virtual Machine Approach" writes one.
//! An instruction runs, then the next one does, unless it is a `Split`,
//! a `Jmp` or an end.

use link_grammar::LinkRelation;

use crate::error::CompileError;
use crate::hir::{
    ConceptIndex, Hir, Origin, Output, Rule, RuleSet, Slot, Translator,
};
use crate::link_pattern::LinkPattern;
use crate::syntax::ast::End;
use crate::syntax::parse;

/// One instruction of the program.
///
/// Every loop passes through a `Split`, because the matcher's cycle guard
/// sits there. A pass that rewrites the program must keep this.
#[derive(Debug)]
pub(crate) enum Instruction<R: LinkRelation> {
    /// Goes to a word without following a link.
    Origin(Origin),
    /// Follows one link.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: End,
    },
    /// Saves the current word.
    Save(Slot),
    /// Tries each target, highest priority first.
    Split(Vec<InstructionId>),
    /// Continues at another instruction.
    Jmp(InstructionId),
    /// A branch's walk succeeded.
    Match(BranchId),
    /// A concept's walk succeeded. Its words are in the fixed slots, so
    /// there is nothing to look up.
    Accept,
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

/// Which branch a `Match` finished, as a position in [`Program`]'s
/// outputs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BranchId(u32);

/// A language's rules, compiled into one program.
///
/// ```ignore
/// let program = Program::<Relation>::compile(source)?;
/// let relations = program.relations(&linkage);
/// ```
#[derive(Debug)]
pub struct Program<R: LinkRelation> {
    /// Every rule and concept, one after the other.
    instructions: Vec<Instruction<R>>,
    /// Where each rule begins, in file order.
    pub(crate) rules: Vec<RuleEntry<R>>,
    /// What each branch builds, indexed by [`BranchId`].
    outputs: Vec<Output>,
    /// Where each concept begins, indexed by [`ConceptIndex`].
    concepts: Vec<InstructionId>,
}

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Vec<LinkPattern<R>>,
    /// The first instruction, which splits over the rule's branches.
    pub start: InstructionId,
    /// The most names any branch saves, to size the captures before the
    /// walk knows its branch.
    pub slots: u16,
}

impl<R: LinkRelation> Program<R> {
    /// The program for the rules in `source`, or the first error in them.
    pub fn compile(source: &str) -> Result<Self, CompileError> {
        let file = parse(source)?;
        let rules = Translator::new(source, &file)?.rule_set()?;
        // An optimisation pass would go here, between compiling the
        // instructions and building the program.
        Ok(Compiler::default().program(rules))
    }

    /// The instruction at `id`.
    pub(crate) fn instruction(
        &self,
        id: InstructionId,
    ) -> &Instruction<R> {
        &self.instructions[id.index()]
    }

    /// What the branch `id` builds.
    pub(crate) fn output(&self, id: BranchId) -> &Output {
        &self.outputs[usize::try_from(id.0).expect("a `u32` fits")]
    }

    /// Where the concept at `index` begins.
    pub(crate) fn concept_start(
        &self,
        index: ConceptIndex,
    ) -> InstructionId {
        self.concepts[usize::from(index.0)]
    }
}

/// Builds the instructions and outputs while walking the HIR. It emits
/// forwards, and fills in a `Split` or a `Jmp` once it knows the target.
struct Compiler<R: LinkRelation> {
    /// The instructions so far.
    instructions: Vec<Instruction<R>>,
    /// What each branch builds, so far.
    outputs: Vec<Output>,
}

impl<R: LinkRelation> Default for Compiler<R> {
    fn default() -> Self {
        Self {
            instructions: Vec::new(),
            outputs: Vec::new(),
        }
    }
}

impl<R: LinkRelation> Compiler<R> {
    /// The program of `rule_set`. Every concept ends at an `Accept`, and
    /// every branch at its own `Match`.
    fn program(mut self, rule_set: RuleSet<R>) -> Program<R> {
        let concepts = rule_set
            .concepts
            .iter()
            .map(|concept| {
                let start = self.next_id();
                self.emit(concept);
                self.push(Instruction::Accept);
                start
            })
            .collect();
        let rules = rule_set
            .rules
            .into_iter()
            .map(|rule| self.rule(rule))
            .collect();
        Program {
            instructions: self.instructions,
            rules,
            outputs: self.outputs,
            concepts,
        }
    }

    /// `rule`, as a split over its branches in priority order.
    ///
    /// `split B1, B2 ; B1: path1 ; match #1 ; B2: path2 ; match #2`
    fn rule(&mut self, rule: Rule<R>) -> RuleEntry<R> {
        let slots = rule
            .branches
            .iter()
            .map(|branch| branch.output.slots)
            .max()
            .expect("a rule has a branch");
        let start = self.push(Instruction::Split(Vec::new()));
        let branches = rule
            .branches
            .into_iter()
            .map(|branch| {
                let branch_start = self.next_id();
                self.emit(&branch.path);
                let id = BranchId(
                    u32::try_from(self.outputs.len())
                        .expect("a file has fewer than 2^32 branches"),
                );
                self.outputs.push(branch.output);
                self.push(Instruction::Match(id));
                branch_start
            })
            .collect();
        self.patch(start, Instruction::Split(branches));
        RuleEntry {
            anchor: rule.anchor,
            start,
            slots,
        }
    }

    /// Emits the instructions of `hir`.
    fn emit(&mut self, hir: &Hir<R>) {
        match hir {
            Hir::Origin(origin) => {
                self.push(Instruction::Origin(*origin));
            }
            Hir::Step { link, end } => {
                self.push(Instruction::Step {
                    link: *link,
                    end: *end,
                });
            }
            Hir::Save(slot) => {
                self.push(Instruction::Save(*slot));
            }
            Hir::Sequence(parts) => {
                parts.iter().for_each(|part| self.emit(part));
            }
            Hir::Choice(alternatives) => self.choice(alternatives),
            Hir::Repeat { item, min, max } => {
                (0..*min).for_each(|_| self.emit(item));
                match max {
                    None => self.star(item),
                    Some(max) => self.optional(item, max - min),
                }
            }
        }
    }

    /// The alternatives in priority order. Each one but the last jumps
    /// over the rest when it is done.
    ///
    /// `a | b -> split L1, L2 ; L1: a ; jmp L3 ; L2: b ; L3:`
    fn choice(&mut self, alternatives: &[Hir<R>]) {
        let split = self.push(Instruction::Split(Vec::new()));
        let mut starts = Vec::new();
        let mut exits = Vec::new();
        for (index, alternative) in alternatives.iter().enumerate() {
            if index > 0 {
                // Ends the alternative before, and is filled in below.
                exits.push(self.push(Instruction::Jmp(split)));
            }
            starts.push(self.next_id());
            self.emit(alternative);
        }
        let end = self.next_id();
        self.patch(split, Instruction::Split(starts));
        for exit in exits {
            self.patch(exit, Instruction::Jmp(end));
        }
    }

    /// `x*`, greedy, so the body comes first.
    ///
    /// `x* -> L1: split L2, L3 ; L2: x ; jmp L1 ; L3:`
    fn star(&mut self, item: &Hir<R>) {
        let split = self.push(Instruction::Split(Vec::new()));
        self.emit(item);
        self.push(Instruction::Jmp(split));
        let end = self.next_id();
        self.patch(split, Instruction::Split(vec![split.next(), end]));
    }

    /// `count` optional copies, nested as `(x (x)?)?`, so every skip goes
    /// to the end.
    ///
    /// `x{0,2} -> split L1, L3 ; L1: x ; split L2, L3 ; L2: x ; L3:`
    fn optional(&mut self, item: &Hir<R>, count: u32) {
        let splits: Vec<_> = (0..count)
            .map(|_| {
                let split = self.push(Instruction::Split(Vec::new()));
                self.emit(item);
                split
            })
            .collect();
        let end = self.next_id();
        for split in splits {
            self.patch(split, Instruction::Split(vec![split.next(), end]));
        }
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
}
