//! The program every rule compiles into. It is a Thompson NFA
//! written as instructions for a backtracking VM, the way Russ Cox's
//! "Regular Expression Matching: the Virtual Machine Approach" writes one.
//! An instruction runs, then the next one does, unless it is a `Split`,
//! a `Jmp` or an end. Each node of the checked HIR emits its own
//! instructions through [`Compile`], by compiling the nodes below it.

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::ast::File;
use crate::error::CompileError;
use crate::hir::{
    ConceptCall, ConceptSlots, LinkEnd, Move, Origin, Path, Quantifier,
    Rule, Slot, Trip, Walk,
};
use crate::link_pattern::LinkPattern;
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
        rules.compile(&mut program);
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

    /// The alternatives in priority order. Each one but the last jumps
    /// over the rest when it is done.
    ///
    /// `a | b -> split L1, L2 ; L1: a ; jmp L3 ; L2: b ; L3:`
    fn choice(&mut self, alternatives: &[Path<R, Slot>]) {
        let split = self.push(Instruction::Split(Vec::new()));
        let mut starts = Vec::new();
        let mut exits = Vec::new();
        for (index, alternative) in alternatives.iter().enumerate() {
            if index > 0 {
                // Ends the alternative before, and is filled in below.
                exits.push(self.push(Instruction::Jmp(split)));
            }
            starts.push(self.next_id());
            alternative.compile(self);
        }
        let end = self.next_id();
        self.patch(split, Instruction::Split(starts));
        for exit in exits {
            self.patch(exit, Instruction::Jmp(end));
        }
    }

    /// `min` copies of `path`, then a star or `max - min` optional
    /// copies.
    ///
    /// `x{2,3} -> x ; x ; split L1, L2 ; L1: x ; L2:`
    fn repeat(
        &mut self,
        path: &Path<R, Slot>,
        Quantifier { min, max }: Quantifier,
    ) {
        (0..min).for_each(|_| path.compile(self));
        match max {
            None => self.star(path),
            Some(max) => self.optional(path, max - min),
        }
    }

    /// `x*`, greedy, so the body comes first.
    ///
    /// `x* -> L1: split L2, L3 ; L2: x ; jmp L1 ; L3:`
    fn star(&mut self, path: &Path<R, Slot>) {
        let split = self.push(Instruction::Split(Vec::new()));
        path.compile(self);
        self.push(Instruction::Jmp(split));
        let end = self.next_id();
        self.patch(split, Instruction::Split(vec![split.next(), end]));
    }

    /// `count` optional copies, nested as `(x (x)?)?`, so every skip goes
    /// to the end.
    ///
    /// `x{0,2} -> split L1, L3 ; L1: x ; split L2, L3 ; L2: x ; L3:`
    fn optional(&mut self, path: &Path<R, Slot>, count: u32) {
        let splits: Vec<_> = (0..count)
            .map(|_| {
                let split = self.push(Instruction::Split(Vec::new()));
                path.compile(self);
                split
            })
            .collect();
        let end = self.next_id();
        for split in splits {
            self.patch(split, Instruction::Split(vec![split.next(), end]));
        }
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
        self.iter().for_each(|part| part.compile(program));
    }
}

/// `walk ; concept1 ; concept2 ; match`, then the rule's entry.
impl<R: LinkRelation> Compile<R> for Rule<R> {
    fn compile(&self, program: &mut Program<R>) {
        let start = program.next_id();
        self.walk.compile(program);
        self.arguments.compile(program);
        program.push(Instruction::Match);
        let arguments =
            self.arguments.iter().map(|argument| argument.slots);
        program.rules.push(RuleEntry {
            anchor: self.anchor.clone(),
            start,
            slots: self.slots,
            output: Output {
                kind: self.relation,
                arguments: arguments.collect(),
            },
        });
    }
}

/// The concept's walk. The rule's `Output` reads its slots.
impl<R: LinkRelation> Compile<R> for ConceptCall<R> {
    fn compile(&self, program: &mut Program<R>) {
        self.walk.compile(program);
    }
}

impl<R: LinkRelation> Compile<R> for Walk<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        self.trips.compile(program);
    }
}

/// The origin, then the path.
impl<R: LinkRelation> Compile<R> for Trip<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        program.push(Instruction::Origin(self.origin));
        self.path.compile(program);
    }
}

impl<R: LinkRelation> Compile<R> for Path<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        self.0.compile(program);
    }
}

impl<R: LinkRelation> Compile<R> for Move<R, Slot> {
    fn compile(&self, program: &mut Program<R>) {
        match self {
            Self::Step { link, end } => {
                program.push(Instruction::Step {
                    link: *link,
                    end: *end,
                });
            }
            Self::Save(slot) => {
                program.push(Instruction::Save(*slot));
            }
            Self::Choice(alternatives) => program.choice(alternatives),
            Self::Repeat { path, quantifier } => {
                program.repeat(path, *quantifier);
            }
        }
    }
}

/// The relation a rule builds once its walk matches.
#[derive(Debug)]
pub(crate) struct Output {
    /// Which relation.
    pub kind: RelationKind,
    /// For each field in order, where its concept's words are.
    pub arguments: Vec<ConceptSlots>,
}

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Vec<LinkPattern<R>>,
    /// The first instruction.
    pub start: InstructionId,
    /// How many names the rule saves, to size the captures.
    pub slots: u16,
    /// What the rule builds once its walk matches.
    pub output: Output,
}

/// One instruction of the program.
///
/// Every loop passes through a `Split`, because the matcher's cycle guard
/// sits there. A pass that rewrites the program must keep this.
#[derive(Debug)]
pub(crate) enum Instruction<R: LinkRelation> {
    /// Goes to a word without following a link.
    Origin(Origin<Slot>),
    /// Follows one link.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: LinkEnd,
    },
    /// Saves the current word.
    Save(Slot),
    /// Tries each target, highest priority first.
    Split(Vec<InstructionId>),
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
