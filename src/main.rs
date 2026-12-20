//! Parses each sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

mod stanza;

use std::collections::HashSet;
use std::error::Error;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::English;
use link_grammar::{Dictionary, Linkage, ParseOptions, Sentence};
use link_rules::FromLinkage;
use penn_treebank::{Phrases, Score, Span, Tree};

use crate::stanza::StanzaServer;

fn main() -> Result<(), Box<dyn Error>> {
    let sentences = ["The US government's privately managed Hungarian \
                      American Enterprise Fund has invested 1 million \
                      Dollars in Hungary's first business that would \
                      establish automated teller machines nationwide."];

    let mut server = StanzaServer::start()?;
    let dictionary = Dictionary::new(English)?;
    let options = ParseOptions::default();
    for (text, stanza_tree) in
        sentences.into_iter().zip(server.trees(sentences))
    {
        let stanza_tree = stanza_tree?;
        let stanza = Tree::try_from(stanza_tree.as_str())?;
        let gold = stanza
            .phrases(text, &stanza.word_spans_in(text)?)
            .expect("word_spans_in gives one span per word");

        let mut sentence = Sentence::new(&dictionary, text)?;
        let (index, linkage, score) = sentence
            .parse_closest(&options, text, &gold)?
            .ok_or("no linkage")?;
        println!("{text}");
        println!("linkage {index}, F1 {:.3}", score.f1());

        let graph = ConceptualGraph::from_linkage(&linkage);
        println!("{graph:#}");
    }
    Ok(())
}

/// Chooses the linkage of a sentence closest to stanza's tree of it.
#[ext(name = ClosestLinkage)]
impl Sentence<'_> {
    /// Parses the sentence, whose text is `text`, with `options`, and
    /// gives the linkage whose phrases are closest to `gold`, its position
    /// and its score. `None` when no valid linkage's tree parses.
    fn parse_closest(
        &mut self,
        options: &ParseOptions,
        text: &str,
        gold: &Phrases,
    ) -> link_grammar::Result<Option<(usize, Linkage<'_>, Score)>> {
        let valid = self.parse(options)?;
        Ok(self.closest_linkage(text, gold, valid))
    }

    /// The linkage among the first `valid` whose phrases are closest to
    /// `gold`, its position and its score. The linkages come cheapest
    /// first, so on a tie the cheaper one wins, and a tree already scored
    /// isn't scored again.
    fn closest_linkage(
        &self,
        text: &str,
        gold: &Phrases,
        valid: usize,
    ) -> Option<(usize, Linkage<'_>, Score)> {
        let mut best: Option<(usize, Linkage, Score)> = None;
        // The trees already scored. A repeat scores the same as an
        // earlier linkage, so it can't win the tie.
        let mut scored = HashSet::new();
        // The rest fail post-processing, and their trees can be cut short.
        for (index, linkage) in self.linkages().take(valid).enumerate() {
            let Some(printed) = linkage.constituent_tree() else {
                continue;
            };
            if scored.contains(&printed) {
                continue;
            }
            let Some(phrases) = linkage.phrases(&printed, text) else {
                continue;
            };
            scored.insert(printed);
            let score = Score::new(gold, &phrases);
            // Strictly greater, so a tie keeps the earlier linkage.
            if best.as_ref().is_none_or(|(_, _, best)| score > *best) {
                best = Some((index, linkage, score));
            }
        }
        best
    }
}

/// The phrases of a linkage, as link grammar's own tree of it gives them.
#[ext(name = LinkagePhrases)]
impl Linkage<'_> {
    /// The phrases of the linkage's tree, `printed` as
    /// `Linkage::constituent_tree` gives it, in the sentence's `text`, or
    /// `None` when that tree doesn't parse, as when a word holds a
    /// bracket, or when it has a different number of words than the
    /// linkage.
    ///
    /// `(S (NP the (ADJP (ADVP privately) managed.v) firm.n) ..)`
    /// -> `S 0..31`, `NP 0..26`, `ADJP 4..21`, `ADVP 4..13`, ..
    fn phrases(&self, printed: &str, text: &str) -> Option<Phrases> {
        let tree = Tree::try_from(printed).ok()?;
        tree.phrases(text, &self.word_spans())
    }

    /// The span of each word in the tree. Link grammar's words, such as
    /// `managed.v`, aren't the sentence's text, but the library knows
    /// where each came from. The tree leaves out the two walls.
    fn word_spans(&self) -> Vec<Span> {
        let words = self.words();
        // `LEFT-WALL` comes first, and `RIGHT-WALL` last.
        let between_walls = words.len() - 2;
        words
            .skip(1)
            .take(between_walls)
            .map(|word| Span::from(word.bytes()))
            .collect()
    }
}
