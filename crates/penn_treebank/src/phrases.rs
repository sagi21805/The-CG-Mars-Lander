//! A tree's phrases as parts of its sentence, and how many a test tree
//! shares with a gold tree (PARSEVAL, Black et al. 1991, which calls a
//! phrase and its span a bracket, as evalb scores them).
//!
//! Two parsers write words differently, `The` and `the`, `managed` and
//! `managed.v`, so phrases are compared by the bytes of the sentence they
//! cover, which both trees share. Punctuation is left out of every span,
//! as evalb's `COLLINS.prm` deletes it, so the two trees can put a `.` at
//! different levels.
//!
//! `The privately managed firm grew.`
//!
//! - stanza: `S 0..31`, `NP 0..26`, `ADJP 4..21`, `VP 27..31`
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
    /// The tree's phrases, given the span of each of its words in
    /// `sentence`, in order. Stanza wraps every tree in `ROOT`, so `ROOT`
    /// isn't counted, as in evalb. `None` when `word_spans` doesn't hold
    /// one span per word, as for link grammar's tree of a linkage that
    /// failed post-processing.
    pub fn phrases(
        &self,
        sentence: &str,
        word_spans: &[Span],
    ) -> Option<Phrases> {
        // Checked once here, so `cover` can expect a span for each word.
        if self.words().len() != word_spans.len() {
            return None;
        }
        let mut reader = PhraseReader {
            sentence,
            word_spans: word_spans.iter(),
            phrases: Vec::new(),
        };
        self.cover(&mut reader);
        reader.phrases.sort();
        Some(Phrases(reader.phrases))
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
        let mut end = 0;
        let mut spans = Vec::new();
        for word in self.words() {
            let text = word.source_text();
            // The first byte after `end` that isn't a space.
            let start =
                sentence.len() - sentence[end..].trim_start().len();
            // `starts_with` rather than `find`, so a word can't jump ahead
            // to a later copy of itself.
            if !sentence[start..].starts_with(text) {
                return Err(AlignError::new(start, text));
            }
            end = start + text.len();
            spans.push(Span { start, end });
        }
        Ok(spans)
    }

    /// The words, left to right.
    fn words(&self) -> Vec<&Word<'s>> {
        match self {
            Self::Phrase(phrase) => {
                phrase.children.iter().flat_map(Self::words).collect()
            }
            Self::Word(word) => vec![word],
        }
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

impl Span {
    /// Whether the span holds only punctuation, the words evalb's
    /// `COLLINS.prm` deletes (`DELETE_LABEL , : `` '' .`). Both trees use
    /// this one test, so they agree on which words are punctuation.
    fn is_punctuation_in(self, sentence: &str) -> bool {
        sentence[self.start..self.end].chars().all(|character| {
            matches!(
                character,
                '.' | ',' | ':' | ';' | '!' | '?' | '"' | '`' | '\'' | '-'
            )
        })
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

/// Reads a tree's phrases, and gives each word the next span.
struct PhraseReader<'a> {
    /// The sentence the spans are in, to tell punctuation by its text.
    /// Link grammar's words have no part of speech, and it writes a comma
    /// as `,.v`.
    sentence: &'a str,
    /// The spans of the words not read yet.
    word_spans: slice::Iter<'a, Span>,
    /// The phrases read so far.
    phrases: Vec<PhraseSpan>,
}

/// A node of a tree, which knows the part of the sentence it covers.
trait Cover {
    /// The node's span, or `None` when it covers only punctuation. A
    /// phrase also adds itself to `reader`.
    fn cover(&self, reader: &mut PhraseReader) -> Option<Span>;
}

impl Cover for Tree<'_> {
    fn cover(&self, reader: &mut PhraseReader) -> Option<Span> {
        match self {
            Self::Phrase(phrase) => phrase.cover(reader),
            Self::Word(word) => word.cover(reader),
        }
    }
}

impl Cover for Phrase<'_> {
    /// From its first word's start to its last word's end, leaving out
    /// punctuation. A phrase of only punctuation isn't counted, as evalb
    /// drops a bracket left empty.
    ///
    /// `(VP (VBD grew) (. .))` in `grew.` -> `0..4`
    fn cover(&self, reader: &mut PhraseReader) -> Option<Span> {
        let mut span: Option<Span> = None;
        // Every child is read, punctuation too, so each word takes its
        // own span.
        for child in &self.children {
            let Some(child) = child.cover(reader) else {
                continue;
            };
            span = Some(match span {
                None => child,
                Some(span) => Span {
                    start: span.start,
                    end: child.end,
                },
            });
        }
        let span = span?;
        if self.tag != PhraseTag::ROOT {
            reader.phrases.push(PhraseSpan {
                span,
                tag: self.tag,
            });
        }
        Some(span)
    }
}

impl Cover for Word<'_> {
    /// The next of the given spans, or `None` for punctuation.
    ///
    /// `(RB privately)` -> `4..13`
    fn cover(&self, reader: &mut PhraseReader) -> Option<Span> {
        let span = *reader.word_spans.next().expect("one span per word");
        (!span.is_punctuation_in(reader.sentence)).then_some(span)
    }
}
