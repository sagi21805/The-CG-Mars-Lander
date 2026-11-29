//! The automaton that every rule and concept compiles into, as
//! `regex-automata`'s Thompson NFA holds many patterns in one table. A
//! `Match` state says which branch finished, the way its `PatternID`
//! does.

mod compiler;

use link_grammar::LinkRelation;

use self::compiler::Compiler;
use crate::error::CompileError;
use crate::hir::{ConceptIndex, Origin, Output, Slot, Translator};
use crate::link_pattern::LinkPattern;
use crate::syntax::ast::End;
use crate::syntax::parse;

/// A reference from one state to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StateId(
    /// The position in [`Program`]'s state table.
    u32,
);

impl StateId {
    /// The position in the state table.
    pub(crate) fn index(self) -> usize {
        usize::try_from(self.0).expect("a `u32` fits in a `usize`")
    }
}

/// What a `Match` state reports, so the matcher knows which branch
/// finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MatchId(
    /// The branch's position in [`Program`]'s outputs.
    u32,
);

impl MatchId {
    /// The position in the output table.
    pub(crate) fn index(self) -> usize {
        usize::try_from(self.0).expect("a `u32` fits in a `usize`")
    }
}

/// One step of the automaton.
///
/// Every loop passes through a `Split`, because the matcher's cycle guard
/// sits there. A pass that rewrites states must keep this.
#[derive(Debug)]
pub(crate) enum State<R: LinkRelation> {
    /// Jumps to a word without following a link.
    Origin {
        /// The word to jump to.
        origin: Origin,
        /// The state to run afterwards.
        next: StateId,
    },
    /// Follows one link.
    Step {
        /// The label the link must match.
        link: LinkPattern<R>,
        /// The end of the link to land on.
        end: End,
        /// The state to run on the word it reaches.
        next: StateId,
    },
    /// Saves the current word.
    Save {
        /// The name to save it to.
        slot: Slot,
        /// The state to run afterwards.
        next: StateId,
    },
    /// Branches the walk, for choices and repetitions.
    Split {
        /// The states to try, highest priority first.
        alternatives: Vec<StateId>,
    },
    /// A branch's walk succeeded.
    Match(
        /// Which branch finished.
        MatchId,
    ),
    /// A concept's walk succeeded. Its words are in the fixed slots, so
    /// there is nothing to look up.
    Accept,
}

/// A language's rules, compiled into one automaton.
///
/// ```ignore
/// let program = Program::<Relation>::compile(source)?;
/// let relations = program.relations(&linkage);
/// ```
#[derive(Debug)]
pub struct Program<R: LinkRelation> {
    /// The one table every rule and concept compiles into.
    states: Vec<State<R>>,
    /// Where each rule begins, in file order.
    pub(crate) rules: Vec<RuleEntry<R>>,
    /// What each branch builds, indexed by [`MatchId`].
    outputs: Vec<Output>,
    /// Where each concept begins, indexed by [`ConceptIndex`]. A concept
    /// always has the three fixed slots, so its start is all it needs.
    concepts: Vec<StateId>,
}

/// What the matcher needs to try one rule.
#[derive(Debug)]
pub(crate) struct RuleEntry<R: LinkRelation> {
    /// The patterns a starting link must match.
    pub anchor: Vec<LinkPattern<R>>,
    /// The first state, which splits over the rule's branches.
    pub start: StateId,
    /// The most names any branch saves, to size the captures before the
    /// walk knows its branch.
    pub slots: u16,
}

impl<R: LinkRelation> Program<R> {
    /// The automaton for the rules in `source`, or the first error in
    /// them.
    pub fn compile(source: &str) -> Result<Self, CompileError> {
        let file = parse(source)?;
        let rules = Translator::new(source, &file)?.rule_set()?;
        // An optimisation pass would go here, between compiling the
        // states and building the program.
        Ok(Compiler::default().program(rules))
    }

    /// The state `id` refers to.
    pub(crate) fn state(&self, id: StateId) -> &State<R> {
        &self.states[id.index()]
    }

    /// What the branch `id` builds.
    pub(crate) fn output(&self, id: MatchId) -> &Output {
        &self.outputs[id.index()]
    }

    /// Where the concept at `index` begins.
    pub(crate) fn concept_start(&self, index: ConceptIndex) -> StateId {
        self.concepts[usize::from(index.0)]
    }
}
