//! Choosing the linkage of a sentence whose phrases are closest to
//! stanza's.

use std::cmp::Reverse;
use std::error::Error;

use link_grammar::{Dictionary, Linkage, ParseOptions, Sentence};
use penn_treebank::{
    LinkWord, Phrases, Score, SentenceWord, TaggedWord, Tree,
};

/// The most linkages a parse keeps, cheapest first.
const LINKAGE_LIMIT: usize = 100;

/// A sentence and stanza's phrases of it, which count as the true ones
/// (PARSEVAL's gold tree).
pub struct GoldSentence<'t> {
    pub text: &'t str,
    phrases: Phrases,
}

/// A parsed sentence and the linkage chosen from it. It keeps the
/// sentence, because a `Linkage` borrows the one it came from.
pub struct BestLinkage<'d> {
    sentence: Sentence<'d>,
    /// The linkage's position among the sentence's, cheapest first.
    pub index: usize,
    /// How close its phrases are to stanza's.
    pub score: Score,
}

impl<'t> GoldSentence<'t> {
    /// The sentence `text`, with the phrases of `stanza_tree`, stanza's
    /// printed tree of it.
    pub fn new(
        text: &'t str,
        stanza_tree: &str,
    ) -> Result<Self, Box<dyn Error>> {
        let tree = Tree::<TaggedWord>::try_from(stanza_tree)?;
        let phrases = tree.find_in(text)?.phrases();
        Ok(Self { text, phrases })
    }

    /// Parses the sentence and chooses the linkage whose phrases are
    /// closest to stanza's. On a tie, the earlier and so cheaper linkage
    /// wins.
    pub fn best_linkage<'d>(
        &self,
        dictionary: &'d Dictionary,
    ) -> Result<BestLinkage<'d>, Box<dyn Error>> {
        // Threads can't share a `ParseOptions`, so each parse has its own.
        let options = ParseOptions::default().linkage_limit(LINKAGE_LIMIT);
        let mut sentence = Sentence::new(dictionary, self.text)?;
        let valid = sentence.parse(&options)?;
        let (score, Reverse(index)) = sentence
            .linkages()
            // The rest fail post-processing, and their trees can be cut
            // short.
            .take(valid)
            .enumerate()
            .filter_map(|(index, linkage)| {
                Some((self.score(&linkage)?, Reverse(index)))
            })
            .max()
            .ok_or("no linkage")?;
        Ok(BestLinkage {
            sentence,
            index,
            score,
        })
    }

    /// How close the phrases of `linkage` are to stanza's, or `None` when
    /// link grammar's tree of it doesn't parse, as when a word holds a
    /// bracket, or has a different number of words than the linkage.
    ///
    /// `(S (NP the (ADJP (ADVP privately) managed.v) firm.n) ..)`
    /// -> `S 0..31`, `NP 0..26`, `ADJP 4..21`, `ADVP 4..13`, ..
    fn score(&self, linkage: &Linkage) -> Option<Score> {
        let printed = linkage.constituent_tree()?;
        let words = linkage.words();
        // The tree leaves out `LEFT-WALL`, which comes first, and
        // `RIGHT-WALL`, which comes last.
        let between_walls = words.len() - 2;
        // Link grammar's words, such as `managed.v`, aren't the sentence's
        // text, but the library knows where each came from.
        let words = words
            .skip(1)
            .take(between_walls)
            .map(|word| SentenceWord::new(self.text, word.bytes()));
        let tree = Tree::<LinkWord>::try_from(printed.as_str())
            .ok()?
            .with_words(words)
            .ok()?;
        Some(Score::new(&self.phrases, &tree.phrases()))
    }
}

impl BestLinkage<'_> {
    /// The chosen linkage.
    pub fn linkage(&self) -> Linkage<'_> {
        self.sentence
            .linkage(self.index)
            .expect("the index is of a linkage the parse kept")
    }
}
