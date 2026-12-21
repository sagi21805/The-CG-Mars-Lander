//! A tree's phrases as parts of its sentence, and how many a test tree
//! shares with a gold tree (PARSEVAL, Black et al. 1991, which calls a
//! phrase and its span a bracket, as evalb scores them).
//!
//! Phrases are compared by the bytes of the sentence they cover, which
//! both trees share. No span includes punctuation, so the two trees can
//! put a `.` at different levels.
//!
//! `The privately managed firm grew.`
//!
//! - stanza: `S 0..31`, `NP 0..26`, `ADJP 4..21`, `VP 27..31`
//! - link grammar: the same, and `ADVP 4..13`
//! - 4 shared, so F1 = 2 * 4 / (4 + 5) = 0.889

use std::cmp::Ordering;

use crate::sentence::{SentenceWord, Span};
use crate::tag::PhraseTag;
use crate::tree::{Phrase, Tree};

/// A phrase, as the part of the sentence it covers and its tag. Sorted by
/// position, then by tag.
///
/// `(ADJP (RB privately) (VBN managed))` -> `ADJP 4..21`
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PhraseSpan {
    span: Span,
    tag: PhraseTag,
}

/// Every phrase of one tree, sorted, so a [`Score`] can look each one up.
#[derive(Debug)]
pub struct Phrases(Vec<PhraseSpan>);

/// How many phrases a test tree shares with a gold tree.
///
/// gold `S NP ADJP VP`, test `S NP ADJP ADVP VP` -> 4 shared of 4 and 5
#[derive(Debug, Clone, Copy)]
pub struct Score {
    /// Phrases in both trees.
    shared: usize,
    /// Phrases in the gold tree.
    gold: usize,
    /// Phrases in the test tree.
    test: usize,
}

impl Tree<SentenceWord> {
    /// The tree's phrases. Stanza wraps every tree in `ROOT`, so `ROOT`
    /// isn't counted, as in evalb.
    pub fn phrases(&self) -> Phrases {
        let mut phrases = Vec::new();
        self.cover(&mut phrases);
        phrases.sort();
        Phrases(phrases)
    }
}

impl Score {
    /// Counts the phrases in both trees, each phrase used once. Both lists
    /// are sorted, so one pass over each finds them, as the merge step of
    /// merge sort does.
    pub fn new(gold: &Phrases, test: &Phrases) -> Self {
        let (mut in_gold, mut in_test, mut shared) = (0, 0, 0);
        while let (Some(gold_phrase), Some(test_phrase)) =
            (gold.0.get(in_gold), test.0.get(in_test))
        {
            match gold_phrase.cmp(test_phrase) {
                Ordering::Less => in_gold += 1,
                Ordering::Greater => in_test += 1,
                Ordering::Equal => {
                    shared += 1;
                    in_gold += 1;
                    in_test += 1;
                }
            }
        }
        Self {
            shared,
            gold: gold.0.len(),
            test: test.0.len(),
        }
    }

    /// `2 * shared / (gold + test)`, from 0 to 1, for printing.
    pub fn f1(&self) -> f64 {
        (2 * self.shared) as f64 / (self.gold + self.test).max(1) as f64
    }
}

/// Equal F1.
impl PartialEq for Score {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

/// Higher F1 is greater. The fractions are compared by cross-multiplying,
/// so float rounding never decides a tie.
impl PartialOrd for Score {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let this = self.shared * (other.gold + other.test);
        let that = other.shared * (self.gold + self.test);
        Some(this.cmp(&that))
    }
}

/// A node of a tree, which knows the part of the sentence it covers.
trait Cover {
    /// The node's span, or `None` when it covers only punctuation. A
    /// phrase also adds itself to `phrases`.
    fn cover(&self, phrases: &mut Vec<PhraseSpan>) -> Option<Span>;
}

impl Cover for Tree<SentenceWord> {
    fn cover(&self, phrases: &mut Vec<PhraseSpan>) -> Option<Span> {
        match self {
            Self::Phrase(phrase) => phrase.cover(phrases),
            Self::Word(word) => word.cover(phrases),
        }
    }
}

impl Cover for Phrase<SentenceWord> {
    /// From its first word's start to its last word's end, leaving out
    /// punctuation. A phrase of only punctuation isn't counted, as evalb
    /// drops a bracket left empty.
    ///
    /// `(VP (VBD grew) (. .))` in `grew.` -> `0..4`
    fn cover(&self, phrases: &mut Vec<PhraseSpan>) -> Option<Span> {
        let span = self
            .children
            .iter()
            .filter_map(|child| child.cover(phrases))
            .reduce(Span::through)?;
        if self.tag != PhraseTag::ROOT {
            phrases.push(PhraseSpan {
                span,
                tag: self.tag,
            });
        }
        Some(span)
    }
}

impl Cover for SentenceWord {
    fn cover(&self, _: &mut Vec<PhraseSpan>) -> Option<Span> {
        match self {
            Self::Text(span) => Some(*span),
            Self::Punctuation => None,
        }
    }
}
