//! Parses each sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

mod gold;
mod stanza;

use std::error::Error;
use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use link_grammar::Dictionary;
use link_grammar::english::English;
use link_rules::FromLinkage;
use rayon::prelude::*;

use crate::gold::GoldSentence;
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
    let start = Instant::now();
    let golds = gold_sentences(&mut server, &sentences)?;
    println!("stanza trees: {:.2?}", start.elapsed());
    let start = Instant::now();
    let reports: Vec<String> = golds
        .par_iter()
        .map(|gold| report(gold, &dictionary))
        .collect();
    println!("linkages and graphs: {:.2?}", start.elapsed());
    for report in reports {
        println!("{report}");
    }
    Ok(())
}

/// Each of `sentences` with stanza's phrases of it, in order. A sentence
/// that stanza fails on, or whose tree doesn't fit it, is printed and left
/// out.
fn gold_sentences<'t>(
    server: &mut StanzaServer,
    sentences: &[&'t str],
) -> Result<Vec<GoldSentence<'t>>, StanzaError> {
    let mut trees = server.trees(sentences);
    let mut golds = Vec::new();
    for text in sentences.iter().copied() {
        let tree =
            trees.next().expect("stanza gives one tree per sentence");
        let gold = match tree {
            Ok(tree) => GoldSentence::new(text, &tree),
            // An exception in stanza belongs to this sentence. Any other
            // error is the pipe's, and no later tree would come.
            Err(error @ StanzaError::Python(_)) => Err(error.into()),
            Err(error) => return Err(error),
        };
        match gold {
            Ok(gold) => golds.push(gold),
            Err(error) => println!("{text}\nfailed: {error}"),
        }
    }
    Ok(golds)
}

/// The sentence, its best linkage and that linkage's graph, or why it has
/// none.
fn report(gold: &GoldSentence, dictionary: &Dictionary) -> String {
    let text = gold.text;
    let best = match gold.best_linkage(dictionary) {
        Ok(best) => best,
        Err(error) => return format!("{text}\nfailed: {error}"),
    };
    let linkage = best.linkage();
    let graph = ConceptualGraph::from_linkage(&linkage);
    let (index, f1) = (best.index, best.score.f1());
    format!("{text}\nlinkage {index}, F1 {f1:.3}\n{graph:#}")
}
