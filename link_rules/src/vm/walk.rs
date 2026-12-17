//! One walk from one starting link, as a depth-first backtracker.

use super::Matcher;
use super::captures::Captures;
use super::linkage_graph::{LinkNode, WordIndex};
use crate::compiler::{Instruction, InstructionId, RuleEntry};
use crate::hir::{LinkSide, Slot};
use link_grammar::Language;

/// One walk from one starting link, as a stack of untried positions. A
/// choice puts aside the positions it doesn't take, and a path that fails
/// takes the newest one instead.
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The positions not tried yet. The next one to try is last.
    untried: Vec<Untried>,
    /// The word in each of the rule's slots.
    slots: Vec<Option<WordIndex>>,
    /// The words the concept calls collected on the current path.
    captures: Captures,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk of `rule` over `matcher`'s linkage from `link`, with the
    /// link's sides in their slots.
    pub(super) fn new(
        matcher: &'m Matcher<'l, L>,
        rule: &RuleEntry<L::Relation>,
        link: &LinkNode<L::Relation>,
    ) -> Self {
        let mut slots = vec![None; usize::from(rule.slots)];
        for side in [LinkSide::Left, LinkSide::Right] {
            slots[Slot::anchor(side).index()] = Some(link.word(side));
        }
        Self {
            matcher,
            untried: Vec::new(),
            slots,
            captures: Captures::default(),
        }
    }

    /// What the first match from `at` captured, trying alternatives in
    /// priority order.
    pub(super) fn run(mut self, mut at: Position) -> Option<Captures> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Origin(slot) => {
                    at.word = self.slots[slot.index()]
                        .expect("a slot is saved before it is read");
                    at.pc = at.pc.next();
                }
                Instruction::Save(slot) => {
                    self.slots[slot.index()] = Some(at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Capture(capture) => {
                    self.captures.add(*capture, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Step(step) => {
                    let pc = at.pc.next();
                    let matcher = self.matcher;
                    // Reversed, so the first word reached is tried first.
                    self.put_aside(
                        matcher
                            .reached(at.word, step)
                            .rev()
                            .map(|word| Position { pc, word }),
                    );
                    at = self.backtrack()?;
                }
                Instruction::Split(first, second) => {
                    self.put_aside([Position { pc: *second, ..at }]);
                    at.pc = *first;
                }
                Instruction::Match => return Some(self.captures),
            }
        }
    }

    /// Puts `positions` on the stack, so the last one is tried next.
    fn put_aside(
        &mut self,
        positions: impl IntoIterator<Item = Position>,
    ) {
        let captures = self.captures.count();
        self.untried.extend(
            positions.into_iter().map(|at| Untried { at, captures }),
        );
    }

    /// The newest untried position, with the captures cut back to its
    /// path. `None` once every position failed.
    fn backtrack(&mut self) -> Option<Position> {
        let Untried { at, captures } = self.untried.pop()?;
        self.captures.keep_first(captures);
        Some(at)
    }
}

/// A position put aside at a choice, with how many captures its path had.
#[derive(Debug, Clone, Copy)]
struct Untried {
    /// Where the path continues.
    at: Position,
    /// How many captures the path had made before the choice.
    captures: usize,
}

/// Where one path of the walk stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Position {
    /// The next instruction to run.
    pub(super) pc: InstructionId,
    /// The current word.
    pub(super) word: WordIndex,
}
