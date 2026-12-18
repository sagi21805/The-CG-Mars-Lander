//! A tree's phrases as parts of its sentence, and how many a test tree
//! shares with a gold tree (PARSEVAL, Black et al. 1991, which calls a
//! phrase and its span a bracket, as evalb scores them).
//!
//! Two parsers write words differently, `The` and `the`, `managed` and
//! `managed.v`, so phrases are compared by the bytes of the sentence they
//! cover, which both trees share.
//!
//! `The privately managed firm grew.`
//!
//! - stanza: `S 0..32`, `NP 0..26`, `ADJP 4..21`, `VP 27..31`
//! - link grammar: the same, and `ADVP 4..13`
//! - 4 shared, so F1 = 2 * 4 / (4 + 5) = 0.889

use std::cmp::Ordering;
use std::ops::Range;
use std::slice;

use crate::error::AlignError;
use crate::tag::PhraseTag;
use crate::tree::{Phrase, Tree, Word};

/// A part of the sentence, as its bytes from `start` up to `end`.
///
/// `privately` in `The privately managed firm grew.` -> `4..13`
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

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

impl<'s> Tree<'s> {
    /// The tree's phrases, given the span of each of its words, in
    /// order. Stanza wraps every tree in `ROOT`, so `ROOT` isn't counted,
    /// as in evalb.
    ///
    /// # Panics
    ///
    /// If `word_spans` doesn't hold one span per word.
    pub fn phrases(&self, word_spans: &[Span]) -> Phrases {
        let mut word_spans = word_spans.iter();
        let mut phrases = Vec::new();
        self.push_phrases(&mut word_spans, &mut phrases);
        assert!(word_spans.next().is_none(), "more spans than words");
        phrases.sort();
        Phrases(phrases)
    }

    /// The span of each word in `sentence`, for a tree whose words are
    /// the sentence's own text, as stanza's are. Each word must come next
    /// in the sentence, after any spaces.
    ///
    /// `(NP (DT The) (NN firm))` in `The firm` -> `[0..3, 4..8]`
    pub fn word_spans_in(
        &self,
        sentence: &str,
    ) -> Result<Vec<Span>, AlignError> {
        let mut at = 0;
        self.words()
            .into_iter()
            .map(|word| {
                let text = word.source_text();
                let start =
                    sentence.len() - sentence[at..].trim_start().len();
                // `starts_with` rather than `find`, so a word can't jump
                // ahead to a later copy of itself.
                sentence[start..]
                    .starts_with(text)
                    .then(|| {
                        at = start + text.len();
                        Span { start, end: at }
                    })
                    .ok_or_else(|| AlignError::new(start, text))
            })
            .collect()
    }

    /// The words, left to right.
    fn words(&self) -> Vec<&Word<'s>> {
        let mut words = Vec::new();
        self.push_words(&mut words);
        words
    }
}

impl Word<'_> {
    /// The word as the sentence writes it. Stanza writes `(` and `)` as
    /// `-LRB-` and `-RRB-`.
    fn source_text(&self) -> &str {
        match self.text {
            "-LRB-" => "(",
            "-RRB-" => ")",
            text => text,
        }
    }
}

impl Score {
    /// Counts the test phrases that are also in gold, each gold phrase
    /// used once.
    pub fn new(gold: &Phrases, test: &Phrases) -> Self {
        let mut unused = gold.0.clone();
        let shared = test
            .0
            .iter()
            .filter(|phrase| match unused.binary_search(phrase) {
                Ok(at) => {
                    unused.remove(at);
                    true
                }
                Err(_) => false,
            })
            .count();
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

/// The bytes of a word, as link grammar's `Word::bytes` gives them.
impl From<Range<usize>> for Span {
    fn from(bytes: Range<usize>) -> Self {
        Self {
            start: bytes.start,
            end: bytes.end,
        }
    }
}

/// A node of a tree, which collects its words and phrases by collecting
/// its children's.
trait Constituent<'s> {
    /// Pushes the node's words, left to right.
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>);

    /// Pushes the node's phrases, takes each word's span from
    /// `word_spans` in order, and returns the node's span.
    fn push_phrases(
        &self,
        word_spans: &mut slice::Iter<Span>,
        phrases: &mut Vec<PhraseSpan>,
    ) -> Span;
}

impl<'s> Constituent<'s> for Tree<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        match self {
            Self::Phrase(phrase) => phrase.push_words(words),
            Self::Word(word) => word.push_words(words),
        }
    }

    fn push_phrases(
        &self,
        word_spans: &mut slice::Iter<Span>,
        phrases: &mut Vec<PhraseSpan>,
    ) -> Span {
        match self {
            Self::Phrase(phrase) => {
                phrase.push_phrases(word_spans, phrases)
            }
            Self::Word(word) => word.push_phrases(word_spans, phrases),
        }
    }
}

impl<'s> Constituent<'s> for Phrase<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        for child in &self.children {
            child.push_words(words);
        }
    }

    fn push_phrases(
        &self,
        word_spans: &mut slice::Iter<Span>,
        phrases: &mut Vec<PhraseSpan>,
    ) -> Span {
        let mut covered = self
            .children
            .iter()
            .map(|child| child.push_phrases(word_spans, phrases));
        let first = covered.next().expect("a phrase has a child");
        let end = covered.last().map_or(first.end, |last| last.end);
        let span = Span {
            start: first.start,
            end,
        };
        if self.tag != PhraseTag::ROOT {
            phrases.push(PhraseSpan {
                span,
                tag: self.tag,
            });
        }
        span
    }
}

impl<'s> Constituent<'s> for Word<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        words.push(self);
    }

    fn push_phrases(
        &self,
        word_spans: &mut slice::Iter<Span>,
        _: &mut Vec<PhraseSpan>,
    ) -> Span {
        *word_spans.next().expect("one span per word")
    }
}
