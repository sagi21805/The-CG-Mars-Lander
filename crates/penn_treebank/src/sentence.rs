//! A tree's words as places in its sentence.
//!
//! Two parsers write words differently, `The` and `the`, `managed` and
//! `managed.v`, so each word is replaced by the bytes of the sentence it
//! came from, which both trees share.

use std::ops::Range;

use crate::error::{AlignError, WordCountError};
use crate::tree::{LinkWord, TaggedWord, Tree};

/// A part of the sentence, as its bytes from `start` up to `end`.
///
/// `privately` in `The privately managed firm grew.` -> `4..13`
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span {
    start: usize,
    end: usize,
}

impl Span {
    /// From the start of this span to the end of `last`, a later one.
    ///
    /// `4..13` through `14..21` -> `4..21`
    pub(crate) fn through(self, last: Self) -> Self {
        Self {
            start: self.start,
            end: last.end,
        }
    }
}

/// A word, as its place in the sentence.
#[derive(Debug, Clone, Copy)]
pub enum SentenceWord {
    /// A word that counts towards the span of each phrase it is in.
    Text(Span),
    /// A word that no phrase's span includes, as evalb's `COLLINS.prm`
    /// deletes it (`DELETE_LABEL , : `` '' .`).
    Punctuation,
}

impl SentenceWord {
    /// The word at `bytes` of `sentence`. Both trees' words are made here,
    /// so they agree on which ones are punctuation.
    pub fn new(sentence: &str, bytes: Range<usize>) -> Self {
        let span = Span {
            start: bytes.start,
            end: bytes.end,
        };
        let is_punctuation = sentence[bytes].chars().all(|character| {
            matches!(
                character,
                '.' | ',' | ':' | ';' | '!' | '?' | '"' | '`' | '\'' | '-'
            )
        });
        if is_punctuation {
            Self::Punctuation
        } else {
            Self::Text(span)
        }
    }
}

impl Tree<TaggedWord<'_>> {
    /// The tree with each word found in `sentence`, because stanza's words
    /// are the sentence's own text. Each word must come next in the
    /// sentence, after any spaces.
    ///
    /// `(NP (DT The) (NN firm))` in `The firm` -> `NP` of `0..3` and
    /// `4..8`
    pub fn find_in(
        self,
        sentence: &str,
    ) -> Result<Tree<SentenceWord>, AlignError> {
        let mut end = 0;
        self.try_map(&mut |word| {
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
            Ok(SentenceWord::new(sentence, start..end))
        })
    }
}

impl Tree<LinkWord<'_>> {
    /// The tree with its words replaced by `words`, in order, because link
    /// grammar's words, such as `managed.v`, aren't the sentence's own
    /// text. Fails when there isn't one of `words` per word, as for a
    /// linkage that failed post-processing.
    pub fn with_words(
        self,
        words: impl IntoIterator<Item = SentenceWord>,
    ) -> Result<Tree<SentenceWord>, WordCountError> {
        let mut words = words.into_iter();
        let tree =
            self.try_map(&mut |_| words.next().ok_or(WordCountError))?;
        match words.next() {
            None => Ok(tree),
            Some(_) => Err(WordCountError),
        }
    }
}

impl<'s> TaggedWord<'s> {
    /// The word as the sentence writes it. Stanza writes `(` and `)` as
    /// `-LRB-` and `-RRB-`.
    fn source_text(&self) -> &'s str {
        match self.text {
            "-LRB-" => "(",
            "-RRB-" => ")",
            text => text,
        }
    }
}
