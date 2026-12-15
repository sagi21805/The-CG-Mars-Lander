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
    /// The words by position, because a `Word`'s index is private.
    words: Vec<Word<'l, L>>,
    /// Each link's label and words, by [`LinkId`], in linkage order.
    link_words: Vec<LinkWords<L::Relation>>,
    /// The links at each word's left end.
    left_links: WordLinks,
    /// The links at each word's right end.
    right_links: WordLinks,
}

impl<'l, L: Language> Matcher<'l, L> {
    /// `program`, ready to run over `linkage`.
    fn new(
        program: &'static Program<L::Relation>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        let words: Vec<_> = linkage.words().collect();
        let link_words: Vec<_> =
            linkage.links().map(|link| LinkWords::from(&link)).collect();
        Self {
            program,
            left_links: WordLinks::new(
                words.len(),
                &link_words,
                LinkSide::Left,
            ),
            right_links: WordLinks::new(
                words.len(),
                &link_words,
                LinkSide::Right,
            ),
            words,
            link_words,
        }
    }

    /// The words that `step` reaches from `word`, by its patterns in
    /// list order, then in linkage order. Landing on the right end means
    /// that `word` is the left end.
    fn reached(
        &self,
        word: WordIndex,
        step: &Step<L::Relation>,
    ) -> impl Iterator<Item = WordIndex> {
        let from = step.side.opposite();
        step.links.0.iter().flat_map(move |pattern| {
            self.links_from(word, from)
                .filter(move |link| pattern.matches(link.label))
                .map(move |link| link.word(step.side))
        })
    }

    /// The links whose `end` is `word`, in linkage order.
    fn links_from(
        &self,
        word: WordIndex,
        end: LinkSide,
    ) -> impl Iterator<Item = &LinkWords<L::Relation>> {
        let word_links = match end {
            LinkSide::Left => &self.left_links,
            LinkSide::Right => &self.right_links,
        };
        word_links
            .of(word)
            .iter()
            .map(|&LinkId(id)| &self.link_words[id])
    }

    /// The word at `index`.
    fn word(&self, WordIndex(index): WordIndex) -> Word<'l, L> {
        self.words[index]
    }

    /// Every rule tried from every link its anchor accepts.
    fn relations(&self) -> Vec<FoundRelation<'l, L>> {
        self.program
            .rules
            .iter()
            .flat_map(|rule| {
                self.link_words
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
        link: &LinkWords<L::Relation>,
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
        captures.words(slot).map(|index| self.word(index)).collect()
    }
}

/// One walk from one starting link.
struct Walk<'m, 'l, L: Language> {
    /// The program and the linkage being walked.
    matcher: &'m Matcher<'l, L>,
    /// The starting link, for `^.L` and `^.R`.
    anchor: &'m LinkWords<L::Relation>,
    /// The splits on the current path, for the cycle guard.
    splits: Vec<Position>,
}

impl<'m, 'l, L: Language> Walk<'m, 'l, L> {
    /// A walk over `matcher`'s linkage from `anchor`.
    fn new(
        matcher: &'m Matcher<'l, L>,
        anchor: &'m LinkWords<L::Relation>,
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

/// A link's label and the words at its ends, read once from the linkage.
#[derive(Debug, Clone, Copy)]
struct LinkWords<R: LinkRelation> {
    /// The link's label, such as `MVp`.
    label: LinkLabel<R>,
    /// The word at the left end.
    left: WordIndex,
    /// The word at the right end.
    right: WordIndex,
}

impl<R: LinkRelation> LinkWords<R> {
    /// The word on `side`.
    fn word(&self, side: LinkSide) -> WordIndex {
        match side {
            LinkSide::Left => self.left,
            LinkSide::Right => self.right,
        }
    }
}

/// The label and the two word positions.
impl<L: Language> From<&Link<'_, L>> for LinkWords<L::Relation> {
    fn from(link: &Link<'_, L>) -> Self {
        Self {
            label: link.label(),
            left: WordIndex(link.left),
            right: WordIndex(link.right),
        }
    }
}

/// The links at one end of each word, each word's links stored together
/// in linkage order.
#[derive(Debug)]
struct WordLinks {
    /// Every link, grouped by word.
    links: Vec<LinkId>,
    /// Where each word's group starts in `links`. One longer than the
    /// word count, so the last word's group ends at `offsets[count]`.
    offsets: Vec<usize>,
}

impl WordLinks {
    /// The links of `link_words` at `end` of each of `word_count` words.
    fn new<R: LinkRelation>(
        word_count: usize,
        link_words: &[LinkWords<R>],
        end: LinkSide,
    ) -> Self {
        let word_at = |&LinkId(id): &LinkId| link_words[id].word(end);
        let mut links: Vec<_> =
            (0..link_words.len()).map(LinkId).collect();
        // Stable, so a word's links stay in linkage order.
        links.sort_by_key(word_at);
        let offsets = (0..=word_count)
            .map(|word| {
                links.partition_point(|id| word_at(id) < WordIndex(word))
            })
            .collect();
        Self { links, offsets }
    }

    /// The links at `word`, in linkage order.
    fn of(&self, WordIndex(word): WordIndex) -> &[LinkId] {
        &self.links[self.offsets[word]..self.offsets[word + 1]]
    }
}

/// A link's position in the linkage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinkId(usize);

/// A word's position in the linkage, as a link names its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct WordIndex(usize);

impl LinkSide {
    /// The other end.
    fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}
