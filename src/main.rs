//! Parses a sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

use std::env;
use std::error::Error;
use std::ops::Range;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Linkage, Sentence};
use link_rules::FromLinkage;
use penn_treebank::{Bracket, Score, Tree};

/// Parses the sentence given as the first argument, and compares its
/// linkages with stanza's tree of it, given as the second.
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (Some(text), Some(gold_tree)) = (args.next(), args.next()) else {
        return Err(
            "usage: the-cg-mars-lander SENTENCE STANZA_TREE".into()
        );
    };

    let gold = Tree::try_from(gold_tree.as_str())?;
    let gold = gold.brackets(&gold.word_spans(&text)?);

    let dictionary = Dictionary::new(English)?;
    let mut sentence = Sentence::new(&dictionary, &text)?;
    sentence.parse()?;

    let (index, linkage, score) =
        closest_linkage(&sentence, &gold).ok_or("no linkage")?;
    println!("linkage {index}, F1 {:.3}", score.f1());

    let mut graph = ConceptualGraph::from_linkage(&sentence, &linkage);
    graph.reduce();
    println!("{graph:#}");
    Ok(())
}

/// The linkage whose tree is closest to `gold`, its position and its
/// score. The linkages come cheapest first, so on a tie the cheapest
/// wins.
fn closest_linkage<'s>(
    sentence: &'s Sentence,
    gold: &[Bracket],
) -> Option<(usize, Linkage<'s>, Score)> {
    let mut best: Option<(usize, Linkage, Score)> = None;
    for (index, linkage) in sentence.linkages().enumerate() {
        let text = linkage.constituent_tree();
        // A word with a bracket in it, such as `(`, breaks link grammar's
        // tree, so that linkage is skipped.
        let Ok(tree) = Tree::try_from(text.as_str()) else {
            continue;
        };
        let score =
            Score::new(gold, &tree.brackets(&leaf_spans(&linkage)));
        // Strictly greater, so a tie keeps the earlier linkage.
        if best.as_ref().is_none_or(|(_, _, best)| score > *best) {
            best = Some((index, linkage, score));
        }
    }
    best
}

/// The bytes of each word between the walls, which are the leaves of
/// [`Linkage::constituent_tree`].
fn leaf_spans(linkage: &Linkage) -> Vec<Range<usize>> {
    let words = linkage.words();
    let between_walls = words.len() - 2;
    words
        .skip(1)
        .take(between_walls)
        .map(|word| word.bytes())
        .collect()
}
