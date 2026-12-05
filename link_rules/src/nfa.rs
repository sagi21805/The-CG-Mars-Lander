//! The program every rule compiles into. It is a Thompson NFA
//! written as instructions for a backtracking VM, the way Russ Cox's
//! "Regular Expression Matching: the Virtual Machine Approach" writes one.
//! An instruction runs, then the next one does, unless it is a `Split`,
//! a `Jmp` or an end.

use conceptual_graphs::RelationKind;
use link_grammar::LinkRelation;

use crate::error::CompileError;
use crate::hir::{
    ConceptSlots, LinkEnd, Move, Origin, Path, Quantifier, Rule, Slot,
    Walk,
};
use crate::link_pattern::LinkPattern;
use crate::lower::lower;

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
    pub fn compile(source: &str) -> Result<Self, CompileError> {
        let rules = lower(source)?;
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
/// Builds the instructions while walking the HIR. It emits
/// forwards, and fills in a `Split` or a `Jmp` once it knows the target.
struct Compiler<R: LinkRelation> {
    /// The instructions so far.
    instructions: Vec<Instruction<R>>,
}

impl<R: LinkRelation> Compiler<R> {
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

    /// The program of `rules`, in file order.
    fn program(mut self, rules: Vec<Rule<R>>) -> Program<R> {
        let rules =
            rules.into_iter().map(|rule| self.rule(rule)).collect();
        Program {
            instructions: self.instructions,
            rules,
        }
    }

    /// `rule`'s walk, then each concept's walk, then `Match`.
    ///
    /// `path ; concept1 ; concept2 ; match`
    fn rule(&mut self, rule: Rule<R>) -> RuleEntry<R> {
        let start = self.next_id();
        self.walk(&rule.walk);
        for argument in &rule.arguments {
            self.walk(&argument.walk);
        }
        self.push(Instruction::Match);
        let arguments =
            rule.arguments.iter().map(|argument| argument.slots);
        RuleEntry {
            anchor: rule.anchor,
            start,
            slots: rule.slots,
            output: Output {
                kind: rule.relation,
                arguments: arguments.collect(),
            },
        }
    }

    /// Emits each trip of `walk` as its origin, then its path.
    fn walk(&mut self, walk: &Walk<R, Slot>) {
        for trip in &walk.trips {
            self.push(Instruction::Origin(trip.origin));
            self.path(&trip.path);
        }
    }

    /// Emits the moves of `path` in order.
    fn path(&mut self, path: &Path<R, Slot>) {
        for part in &path.0 {
            match part {
                Move::Step { link, end } => {
                    self.push(Instruction::Step {
                        link: *link,
                        end: *end,
                    });
                }
                Move::Save(slot) => {
                    self.push(Instruction::Save(*slot));
                }
                Move::Choice(alternatives) => self.choice(alternatives),
                Move::Repeat {
                    path,
                    quantifier: Quantifier { min, max },
                } => {
                    (0..*min).for_each(|_| self.path(path));
                    match max {
                        None => self.star(path),
                        Some(max) => self.optional(path, max - min),
                    }
                }
            }
        }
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
            self.path(alternative);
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
    fn star(&mut self, path: &Path<R, Slot>) {
        let split = self.push(Instruction::Split(Vec::new()));
        self.path(path);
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
                self.path(path);
                split
            })
            .collect();
        let end = self.next_id();
        for split in splits {
            self.patch(split, Instruction::Split(vec![split.next(), end]));
        }
    }
}

impl<R: LinkRelation> Default for Compiler<R> {
    fn default() -> Self {
        Self {
            instructions: Vec::new(),
        }
    }
}
