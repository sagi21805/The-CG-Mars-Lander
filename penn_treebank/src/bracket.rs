//! A tree's labelled brackets (PARSEVAL, Black et al. 1991, as evalb
//! scores them).
//!
//! A bracket's ends are bytes of the sentence, not word positions, so two
//! trees that split the sentence into different words still compare.
//! Stanza writes `Hungary's` as two words and link grammar as `Hungary.l`
//! and `'s.p`, and both cover the same bytes.

use std::ops::Range;
use std::slice;

use crate::error::AlignError;
use crate::tag::PhraseTag;
use crate::tree::{Phrase, Tree, Word};

/// A phrase, as the bytes of the sentence it covers and its tag. Brackets
/// sort by position, then by tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bracket {
    /// The byte where the phrase starts.
    pub start: usize,
    /// The byte past the phrase's end.
    pub end: usize,
    /// The phrase's tag.
    pub tag: PhraseTag,
}

impl<'s> Tree<'s> {
    /// The words, left to right.
    pub fn words(&self) -> Vec<&Word<'s>> {
        let mut words = Vec::new();
        self.push_words(&mut words);
        words
    }

    /// The labelled brackets, sorted. The words cover `spans`, in order.
    ///
    /// # Panics
    ///
    /// If `spans` doesn't hold one range per word.
    pub fn brackets(&self, spans: &[Range<usize>]) -> Vec<Bracket> {
        let mut spans = spans.iter();
        let mut brackets = Vec::new();
        self.push_brackets(&mut spans, &mut brackets);
        assert!(spans.next().is_none(), "more spans than words");
        brackets.sort();
        brackets
    }

    /// The bytes of `sentence` each word covers. Each word must come next
    /// in `sentence`, after any whitespace.
    pub fn word_spans(
        &self,
        sentence: &str,
    ) -> Result<Vec<Range<usize>>, AlignError> {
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
                        start..at
                    })
                    .ok_or_else(|| AlignError::new(start, text))
            })
            .collect()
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

/// A node of a tree, which collects its words and brackets by collecting
/// its children's.
trait Constituent<'s> {
    /// Pushes the node's words, left to right.
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>);

    /// Pushes the node's brackets, takes each word's bytes from `spans`
    /// in order, and returns the bytes the node covers.
    fn push_brackets(
        &self,
        spans: &mut slice::Iter<Range<usize>>,
        brackets: &mut Vec<Bracket>,
    ) -> Range<usize>;
}

impl<'s> Constituent<'s> for Tree<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        match self {
            Self::Phrase(phrase) => phrase.push_words(words),
            Self::Word(word) => word.push_words(words),
        }
    }

    fn push_brackets(
        &self,
        spans: &mut slice::Iter<Range<usize>>,
        brackets: &mut Vec<Bracket>,
    ) -> Range<usize> {
        match self {
            Self::Phrase(phrase) => phrase.push_brackets(spans, brackets),
            Self::Word(word) => word.push_brackets(spans, brackets),
        }
    }
}

impl<'s> Constituent<'s> for Phrase<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        for child in &self.children {
            child.push_words(words);
        }
    }

    /// Stanza puts `ROOT` around every tree, so it pushes no bracket, as
    /// in evalb. Link grammar's trees have no `ROOT`.
    fn push_brackets(
        &self,
        spans: &mut slice::Iter<Range<usize>>,
        brackets: &mut Vec<Bracket>,
    ) -> Range<usize> {
        let mut covered = self
            .children
            .iter()
            .map(|child| child.push_brackets(spans, brackets));
        let first = covered.next().expect("a phrase has a child");
        let end = covered.last().map_or(first.end, |last| last.end);
        if self.tag != PhraseTag::ROOT {
            brackets.push(Bracket {
                start: first.start,
                end,
                tag: self.tag,
            });
        }
        first.start..end
    }
}

/// A word is no bracket. evalb leaves out part-of-speech tags too.
impl<'s> Constituent<'s> for Word<'s> {
    fn push_words<'t>(&'t self, words: &mut Vec<&'t Word<'s>>) {
        words.push(self);
    }

    fn push_brackets(
        &self,
        spans: &mut slice::Iter<Range<usize>>,
        _: &mut Vec<Bracket>,
    ) -> Range<usize> {
        spans.next().expect("one span per word").clone()
    }
}
