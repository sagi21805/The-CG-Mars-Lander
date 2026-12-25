//! Takes the sentences in batches, in parallel. Each batch gets stanza's
//! trees in one request. Each sentence of it is then parsed with link
//! grammar's default options, and the linkage whose phrase structure is
//! closest to stanza's tree gives the conceptual graph.

use std::error::Error;
use std::sync::Mutex;
use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Sentence};
use link_rules::FromLinkage;
use rayon::prelude::*;
use the_cg_mars_lander::{
    BATCH, ClosestLinkage, SentenceError, StanzaError, StanzaServer,
};

fn main() -> Result<(), Box<dyn Error>> {
    // let sentences = ["The US government's privately managed Hungarian \
    //                   American Enterprise Fund has invested 1 million \
    //                   Dollars in Hungary's first business that would \
    //                   establish automated teller machines nationwide."];

    let sentences = include_str!("../data/cat.txt")
        .lines()
        .collect::<Vec<&str>>();

    let start = Instant::now();
    let stanza = Mutex::new(StanzaServer::start()?);
    println!("stanza started: {:.2?}", start.elapsed());
    let start = Instant::now();
    let dictionary = Dictionary::new(English)?;
    println!("dictionary loaded: {:.2?}", start.elapsed());
    let start = Instant::now();
    let reports = sentences
        .par_chunks(BATCH)
        .map(|batch| {
            // The lock ends with this statement, so another batch can use
            // stanza while this one runs link grammar.
            let trees = stanza
                .lock()
                .expect("no thread panics while it talks to stanza")
                .trees(batch)?;
            Ok(batch
                .par_iter()
                .zip_eq(trees)
                .map(|(text, tree)| report(text, &tree?, &dictionary))
                .collect::<Vec<_>>())
        })
        .collect::<Result<Vec<_>, StanzaError>>()?;
    for (text, report) in
        sentences.iter().zip(reports.into_iter().flatten())
    {
        println!("{text}");
        match report {
            Ok(report) => println!("{report}"),
            Err(error) => println!("failed: {error}"),
        }
    }
    println!("graphs: {:.2?}", start.elapsed());
    Ok(())
}

/// The linkage of `text` whose phrases are closest to those of
/// `stanza_tree`, stanza's printed tree of it, and that linkage's graph.
fn report(
    text: &str,
    stanza_tree: &str,
    dictionary: &Dictionary,
) -> Result<String, SentenceError> {
    let mut sentence = Sentence::new(dictionary, text)?;
    let (index, linkage, score) =
        sentence.closest_linkage(text, stanza_tree)?;
    let graph = ConceptualGraph::from_linkage(&linkage);
    Ok(format!("linkage {index}, F1 {:.3}\n{graph:#}", score.f1()))
}
