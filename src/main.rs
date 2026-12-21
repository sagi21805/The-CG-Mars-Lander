//! Parses each sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

mod stanza;

use std::collections::HashSet;
use std::error::Error;
use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::English;
use link_grammar::{Dictionary, Linkage, ParseOptions, Sentence};
use link_rules::FromLinkage;
use penn_treebank::{Phrases, Score, Span, Tree};

use crate::stanza::{StanzaError, StanzaServer};

fn main() -> Result<(), Box<dyn Error>> {
    // let sentences = ["The US government's privately managed Hungarian \
    //                   American Enterprise Fund has invested 1 million \
    //                   Dollars in Hungary's first business that would \
    //                   establish automated teller machines nationwide."];

    let sentences = include_str!("../data/alan_turing_sentences.txt")
        .lines()
        .collect::<Vec<&str>>();

    let start = Instant::now();
    let mut server = StanzaServer::start()?;
    println!("stanza started: {:.2?}", start.elapsed());
    let start = Instant::now();
    let dictionary = Dictionary::new(English)?;
    println!("dictionary loaded: {:.2?}", start.elapsed());
    let options = ParseOptions::default().linkage_limit(100);
    let mut trees = server.trees(&sentences);
    for text in sentences.iter().copied() {
        println!("{text}");
        // The first sentence of a batch waits for the whole batch, and the
        // rest find their tree already there.
        let start = Instant::now();
        let stanza_tree =
            trees.next().expect("stanza gives one tree per sentence");
        println!("stanza tree: {:.2?}", start.elapsed());
        // An exception in stanza belongs to this sentence. Any other error
        // is the pipe's, and no later tree would come.
        let stanza_tree = match stanza_tree {
            Ok(stanza_tree) => stanza_tree,
            Err(StanzaError::Python(error)) => {
                println!("stanza failed: {error}");
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        if let Err(error) =
            print_graph(&dictionary, &options, text, &stanza_tree)
        {
            println!("failed: {error}");
        }
    }
    Ok(())
}

/// Parses `text`, picks the linkage closest to `stanza_tree`, stanza's
/// tree of it, and prints that linkage and its graph.
fn print_graph(
    dictionary: &Dictionary,
    options: &ParseOptions,
    text: &str,
    stanza_tree: &str,
) -> Result<(), Box<dyn Error>> {
    let start = Instant::now();
    let stanza = Tree::try_from(stanza_tree)?;
    let gold = stanza
        .phrases(text, &stanza.word_spans_in(text)?)
        .expect("word_spans_in gives one span per word");
    println!("stanza phrases: {:.2?}", start.elapsed());

    let start = Instant::now();
    let mut sentence = Sentence::new(dictionary, text)?;
    let valid = sentence.parse(options)?;
    println!("link grammar parse: {:.2?}", start.elapsed());

    let start = Instant::now();
    let closest = sentence.closest_linkage(text, &gold, valid);
    println!("closest linkage: {:.2?}", start.elapsed());
    let (index, linkage, score) = closest.ok_or("no linkage")?;
    println!("linkage {index}, F1 {:.3}", score.f1());

    let start = Instant::now();
    let graph = ConceptualGraph::from_linkage(&linkage);
    println!("graph: {:.2?}", start.elapsed());
    println!("{graph:#}");
    Ok(())
}

/// Chooses the linkage of a sentence closest to stanza's tree of it.
#[ext(name = ClosestLinkage)]
impl Sentence<'_> {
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
