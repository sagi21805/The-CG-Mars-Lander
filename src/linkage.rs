//! The linkage of a sentence closest to stanza's tree, by its phrases.

use std::cmp::Reverse;

use extend::ext;
use link_grammar::{Linkage, ParseOptions, Sentence};
use penn_treebank::{
    LinkWord, Phrases, Score, SentenceWord, TaggedWord, Tree,
};

use crate::error::SentenceError;

/// The most linkages a parse keeps, cheapest first.
const LINKAGE_LIMIT: usize = 100;

/// Chooses the linkage of a sentence closest to stanza's tree of it.
#[ext(name = ClosestLinkage)]
pub impl Sentence<'_> {
    /// Parses the sentence, whose text is `text`, and gives the linkage
    /// whose phrases are closest to those of `stanza_tree`, stanza's
    /// printed tree of it, with its position and its score.
    fn closest_linkage(
        &mut self,
        text: &str,
        stanza_tree: &str,
    ) -> Result<(usize, Linkage<'_>, Score), SentenceError> {
        let gold = Tree::<TaggedWord>::try_from(stanza_tree)?
            .find_in(text)?
            .phrases();
        // Threads can't share a `ParseOptions`, so each parse has its own.
        let options = ParseOptions::default().linkage_limit(LINKAGE_LIMIT);
        let valid = self.parse(&options)?;
        self.linkages()
            // The rest fail post-processing, and their trees can be cut
            // short.
            .take(valid)
            .enumerate()
            .filter_map(|(index, linkage)| {
                let score = Score::new(&gold, &linkage.phrases(text)?);
                Some((index, linkage, score))
            })
            // On a tie, the earlier and so cheaper linkage wins.
            .max_by_key(|(index, _, score)| (*score, Reverse(*index)))
            .ok_or(SentenceError::NoLinkage)
    }
}

/// The phrases of a linkage, as link grammar's own tree of it gives them.
#[ext(name = LinkagePhrases)]
pub impl Linkage<'_> {
    /// The phrases of the linkage in its sentence, `text`, or `None` when
    /// link grammar's tree of it doesn't parse, as when a word holds a
    /// bracket, or has a different number of words than the linkage.
    ///
    /// `(S (NP the (ADJP (ADVP privately) managed.v) firm.n) ..)`
    /// -> `S 0..31`, `NP 0..26`, `ADJP 4..21`, `ADVP 4..13`, ..
    fn phrases(&self, text: &str) -> Option<Phrases> {
        let printed = self.constituent_tree()?;
        let words = self.words();
        // The tree leaves out `LEFT-WALL`, which comes first, and
        // `RIGHT-WALL`, which comes last.
        let between_walls = words.len() - 2;
        // Link grammar's words, such as `managed.v`, aren't the sentence's
        // text, but the library knows where each came from.
        let words = words
            .skip(1)
            .take(between_walls)
            .map(|word| SentenceWord::new(text, word.bytes()));
        let tree = Tree::<LinkWord>::try_from(printed.as_str())
            .ok()?
            .with_words(words)
            .ok()?;
        Some(tree.phrases())
    }
}
