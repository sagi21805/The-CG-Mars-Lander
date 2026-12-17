//! One walk from one starting link, as a depth-first backtracker.

use super::Matcher;
use super::captures::Captures;
use super::linkage_graph::{LinkNode, WordIndex};
use crate::compiler::{Instruction, InstructionId};
use crate::hir::{Origin, Slot};
use link_grammar::Language;

/// One walk from one starting link. It keeps its own call stack. A choice
/// calls the positions it leads to, one at a time, and a path that fails
/// returns to the newest choice. The rest of the rule runs inside the
/// call, so a match ends the walk without returning.
pub(super) struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The starting link, for `^.L` and `^.R`.
    anchor: &'m LinkNode<L::Relation>,
    /// The choices that led to the current path, oldest first.
    frames: Vec<Frame>,
    /// What the current path has saved.
    captures: Captures,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk over `matcher`'s linkage from `anchor`.
    pub(super) fn new(
        matcher: &'m Matcher<'l, L>,
        anchor: &'m LinkNode<L::Relation>,
    ) -> Self {
        Self {
            matcher,
            anchor,
            frames: Vec::new(),
            captures: Captures::default(),
        }
    }

    /// What the first match from `at` saved, trying alternatives in
    /// priority order.
    pub(super) fn run(mut self, mut at: Position) -> Option<Captures> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Origin(origin) => {
                    at.word = self.origin_word(*origin);
                    at.pc = at.pc.next();
                }
                Instruction::Save(slot) => {
                    self.captures.save(*slot, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Step(step) => {
                    let pc = at.pc.next();
                    let positions = self
                        .matcher
                        .reached(at.word, step)
                        .map(|word| Position { pc, word })
                        .collect();
                    at = self.call(positions)?;
                }
                Instruction::Split(first, second) => {
                    let positions = [*first, *second]
                        .map(|pc| Position { pc, ..at })
                        .to_vec();
                    at = self.call(positions)?;
                }
                Instruction::Match => return Some(self.captures),
            }
        }
    }

    /// The word `origin` goes to.
    fn origin_word(&self, origin: Origin<Slot>) -> WordIndex {
        match origin {
            Origin::Anchor(side) => self.anchor.word(side),
            Origin::Saved(slot) => self
                .captures
                .last(slot)
                .expect("lowering checked that the name is saved"),
        }
    }

    /// Calls the first of `positions`. With none, the path fails, and the
    /// newest choice that has a position left calls that one instead.
    /// `None` once every choice failed.
    fn call(&mut self, positions: Vec<Position>) -> Option<Position> {
        self.frames.push(Frame {
            untried: positions.into_iter(),
            saves: self.captures.count(),
        });
        loop {
            let frame = self.frames.last_mut()?;
            if let Some(at) = frame.untried.next() {
                self.captures.keep_first(frame.saves);
                return Some(at);
            }
            self.frames.pop();
        }
    }
}

/// A choice between positions, waiting for the one it called to fail.
struct Frame {
    /// The positions not tried yet, in priority order.
    untried: std::vec::IntoIter<Position>,
    /// How many saves the path had made before the choice.
    saves: usize,
}

/// Where one path of the walk stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Position {
    /// The next instruction to run.
    pub(super) pc: InstructionId,
    /// The current word.
    pub(super) word: WordIndex,
}
