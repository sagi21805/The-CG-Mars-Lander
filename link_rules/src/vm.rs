//! Runs the program over a linkage. A depth-first backtracker tries
//! alternatives in priority order, so the first match it finds is the
//! highest-priority one, and each starting link gives at most one
//! relation.

use std::collections::BTreeSet;

use conceptual_graphs::{Concept, Context, FoundRelation};
use link_grammar::{
    Language, Link, LinkLabel, LinkRelation, Linkage, Word,
};

use crate::hir::{ConceptSlots, LinkSide, Origin, Slot, Step};
use crate::nfa::{Instruction, InstructionId, Program, RuleEntry};

impl<R: LinkRelation> Program<R> {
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

/// A program applied to one linkage.
struct Matcher<'l, L: Language> {
    /// The compiled rules.
    program: &'static Program<L::Relation>,
    /// The linkage's words and links.
    graph: LinkageGraph<'l, L>,
}

impl<'l, L: Language> Matcher<'l, L> {
    /// `program`, ready to run over `linkage`.
    fn new(
        program: &'static Program<L::Relation>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        Self {
            program,
            graph: LinkageGraph::new(linkage),
        }
    }

    /// The words that `step` reaches from `word`, by its patterns in
    /// list order, then in linkage order.
    fn reached(
        &self,
        word: WordIndex,
        step: &Step<L::Relation>,
    ) -> impl Iterator<Item = WordIndex> {
        step.links.0.iter().flat_map(move |pattern| {
            self.graph
                .links_beside(word, step.side)
                .filter(move |link| pattern.matches(link.label))
                .map(move |link| link.word(step.side))
        })
    }

    /// Every rule tried from every link its anchor accepts.
    fn relations(&self) -> Vec<FoundRelation<'l, L>> {
        self.program
            .rules
            .iter()
            .flat_map(|rule| {
                self.graph
                    .links
                    .iter()
                    .filter(|link| rule.anchor.matches(link.label))
                    .filter_map(|link| self.rule_relation(rule, link))
            })
            .collect()
    }

    /// The relation that `rule` builds when it starts from `link`.
    fn rule_relation(
        &self,
        rule: &RuleEntry<L::Relation>,
        link: &LinkNode<L::Relation>,
    ) -> Option<FoundRelation<'l, L>> {
        // A rule's walk is trips, and every trip begins at an origin, so
        // the first word is a placeholder.
        let start = Position {
            pc: rule.start,
            word: link.word(LinkSide::Left),
            captures: Captures::new(rule.slots),
        };
        let captures = Walk::new(self, link).run(start)?;
        Some(rule.output.map(|slots| self.concept(slots, &captures)))
    }

    /// The concept whose inlined walk saved its words to `slots`.
    fn concept(
        &self,
        slots: ConceptSlots,
        captures: &Captures,
    ) -> Concept<'l, L> {
        Concept {
            words: self.words_in(captures, slots.words),
            context: Context {
                quantity: self.words_in(captures, slots.quantity),
                ..Context::default()
            },
        }
    }

    /// The words saved to `slot`, in sentence order.
    fn words_in(
        &self,
        captures: &Captures,
        slot: Slot,
    ) -> Vec<Word<'l, L>> {
        captures
            .words(slot)
            .map(|index| self.graph.word(index).word)
            .collect()
    }
}

/// One walk from one starting link.
struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The starting link, for `^.L` and `^.R`.
    anchor: &'m LinkNode<L::Relation>,
    /// The splits on the current path, for the cycle guard.
    splits: Vec<Position>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk over `matcher`'s linkage from `anchor`.
    fn new(
        matcher: &'m Matcher<'l, L>,
        anchor: &'m LinkNode<L::Relation>,
    ) -> Self {
        Self {
            matcher,
            anchor,
            splits: Vec::new(),
        }
    }

    /// What the first match from `at` saved, trying alternatives in
    /// priority order.
    fn run(&mut self, mut at: Position) -> Option<Captures> {
        let program = self.matcher.program;
        loop {
            match program.instruction(at.pc) {
                Instruction::Origin(origin) => {
                    at.word = self.origin_word(*origin, &at.captures);
                    at.pc = at.pc.next();
                }
                Instruction::Save(slot) => {
                    at.captures.save(*slot, at.word);
                    at.pc = at.pc.next();
                }
                Instruction::Jmp(target) => at.pc = *target,
                Instruction::Step(step) => return self.step(&at, step),
                Instruction::Split(first, second) => {
                    return self.split(at, [*first, *second]);
                }
                Instruction::Match => return Some(at.captures),
            }
        }
    }

    /// The word `origin` goes to.
    fn origin_word(
        &self,
        origin: Origin<Slot>,
        captures: &Captures,
    ) -> WordIndex {
        match origin {
            Origin::Anchor(side) => self.anchor.word(side),
            Origin::Saved(slot) => captures
                .last(slot)
                .expect("lowering checked that the name is saved"),
        }
    }

    /// Follows each link from `at` that `step` reaches, in the order
    /// [`Matcher::reached`] gives.
    fn step(
        &mut self,
        at: &Position,
        step: &Step<L::Relation>,
    ) -> Option<Captures> {
        let matcher = self.matcher;
        matcher.reached(at.word, step).find_map(|word| {
            self.run(Position {
                pc: at.pc.next(),
                word,
                captures: at.captures.clone(),
            })
        })
    }

    /// Tries the targets in order. A path that returns to a split with
    /// nothing changed stops there, which ends every loop, because a
    /// sentence has finitely many words to save.
    fn split(
        &mut self,
        at: Position,
        targets: [InstructionId; 2],
    ) -> Option<Captures> {
        if self.splits.contains(&at) {
            return None;
        }
        self.splits.push(at.clone());
        let matched = targets
            .into_iter()
            .find_map(|pc| self.run(Position { pc, ..at.clone() }));
        self.splits.pop();
        matched
    }
}

/// Where one path of the walk stands.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Position {
    /// The next instruction to run.
    pc: InstructionId,
    /// The current word.
    word: WordIndex,
    /// What this path has saved.
    captures: Captures,
}

/// Every name of one rule along one path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Captures(
    /// One capture per name, indexed by [`Slot`].
    Vec<Capture>,
);

impl Captures {
    /// `slots` names with nothing saved.
    fn new(slots: u16) -> Self {
        Self(vec![Capture::default(); usize::from(slots)])
    }

    /// Saves `word` to `slot`.
    fn save(&mut self, slot: Slot, word: WordIndex) {
        let capture = &mut self.0[slot.index()];
        capture.words.insert(word);
        capture.last = Some(word);
    }

    /// The latest word saved to `slot`, for `@name`.
    fn last(&self, slot: Slot) -> Option<WordIndex> {
        self.0[slot.index()].last
    }

    /// Every word saved to `slot`, once each, in sentence order.
    fn words(&self, slot: Slot) -> impl Iterator<Item = WordIndex> {
        self.0[slot.index()].words.iter().copied()
    }
}

/// What one name holds. A set, not a list, because a sentence has
/// finitely many words, which bounds the captures and lets the cycle guard
/// end every walk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Capture {
    /// Every word saved to the name, in sentence order.
    words: BTreeSet<WordIndex>,
    /// The latest word saved.
    last: Option<WordIndex>,
}

/// The linkage's words and links, each pointing at the other.
struct LinkageGraph<'l, L: Language> {
    /// Each word and the links on each side of it, by [`WordIndex`].
    words: Vec<WordNode<'l, L>>,
    /// Each link's label and words, by [`LinkId`], in linkage order.
    links: Vec<LinkNode<L::Relation>>,
}

impl<'l, L: Language> LinkageGraph<'l, L> {
    /// `linkage`'s words and links.
    fn new(linkage: &'l Linkage<'l, L>) -> Self {
        let links: Vec<_> =
            linkage.links().map(|link| LinkNode::from(&link)).collect();
        let mut words: Vec<_> =
            linkage.words().map(WordNode::new).collect();
        // In linkage order, so each word's links stay in linkage order.
        for (id, link) in links.iter().enumerate() {
            words[link.left.0].right.push(LinkId(id));
            words[link.right.0].left.push(LinkId(id));
        }
        Self { words, links }
    }

    /// The word at `index`.
    fn word(&self, WordIndex(index): WordIndex) -> &WordNode<'l, L> {
        &self.words[index]
    }

    /// The link at `id`.
    fn link(&self, LinkId(id): LinkId) -> &LinkNode<L::Relation> {
        &self.links[id]
    }

    /// The links on `side` of `word`, in linkage order.
    fn links_beside(
        &self,
        word: WordIndex,
        side: LinkSide,
    ) -> impl Iterator<Item = &LinkNode<L::Relation>> {
        self.word(word).links(side).iter().map(|&id| self.link(id))
    }
}

/// A link's label and the words on each side of it, read once from the
/// linkage.
#[derive(Debug, Clone, Copy)]
struct LinkNode<R: LinkRelation> {
    /// The link's label, such as `MVp`.
    label: LinkLabel<R>,
    /// The word on the link's left.
    left: WordIndex,
    /// The word on the link's right.
    right: WordIndex,
}

impl<R: LinkRelation> LinkNode<R> {
    /// The word on `side`.
    fn word(&self, side: LinkSide) -> WordIndex {
        match side {
            LinkSide::Left => self.left,
            LinkSide::Right => self.right,
        }
    }
}

/// The label and the two word positions.
impl<L: Language> From<&Link<'_, L>> for LinkNode<L::Relation> {
    fn from(link: &Link<'_, L>) -> Self {
        Self {
            label: link.label(),
            left: WordIndex(link.left),
            right: WordIndex(link.right),
        }
    }
}

/// A word and the links on each side of it.
struct WordNode<'l, L: Language> {
    /// The word itself.
    word: Word<'l, L>,
    /// The links to the word's left, in linkage order.
    left: Vec<LinkId>,
    /// The links to the word's right, in linkage order.
    right: Vec<LinkId>,
}

impl<'l, L: Language> WordNode<'l, L> {
    /// `word`, with no links yet.
    fn new(word: Word<'l, L>) -> Self {
        Self {
            word,
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    /// The links on `side` of the word, in linkage order.
    fn links(&self, side: LinkSide) -> &[LinkId] {
        match side {
            LinkSide::Left => &self.left,
            LinkSide::Right => &self.right,
        }
    }
}

/// A link's position in the linkage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinkId(usize);

/// A word's position in the linkage, as a link names its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct WordIndex(usize);
