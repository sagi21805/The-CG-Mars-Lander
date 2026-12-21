//! A linkage's phrases, to score against stanza's.

use extend::ext;
use link_grammar::Linkage;
use penn_treebank::{LinkWord, Phrases, SentenceWord, Tree};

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
