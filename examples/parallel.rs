//! Parses each line of `hp.txt` on a rayon thread pool, builds its
//! conceptual graph and prints the total wall time. `src/main.rs` is the
//! single-threaded version.
//!
//! ```sh
//! cargo run --release --example parallel
//! ```

use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Sentence, Verbosity, set_verbosity};
use link_rules::FromLinkage;
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;

/// The file whose lines are parsed, relative to the package root.
const SOURCE: &str = "hp.txt";

/// The most linkages each parse ranks.
const LINKAGE_LIMIT: usize = 1;

/// The highest disjunct cost a parse allows. `None` keeps the English
/// dictionary's `max-disjunct-cost`, which is 10, higher than any English
/// disjunct costs.
const DISJUNCT_COST: Option<f32> = Some(10.0);

/// The longest link, in words, a parse considers. `None` keeps
/// link-grammar's default.
const SHORT_LENGTH: Option<usize> = None;

/// The most words a linkage may leave unlinked. `None` keeps
/// link-grammar's default, which is zero.
const MAX_NULL_COUNT: Option<usize> = None;

/// How much link-grammar prints to stderr.
const VERBOSITY: Verbosity = Verbosity::Silent;

/// How many threads parse. `None` uses rayon's default, one per core.
const THREADS: Option<usize> = None;

/// The rank of the linkage each graph is built from, where 0 is the
/// cheapest.
const LINKAGE_RANK: usize = 0;

fn main() {
    set_verbosity(VERBOSITY);
    let dictionary = Dictionary::new(English)
        .expect("the bundled English dictionary loads");
    let text = std::fs::read_to_string(SOURCE)
        .expect("the source file exists and is UTF-8");
    let sentences: Vec<&str> =
        text.lines().filter(|line| !line.is_empty()).collect();
    let pool = ThreadPoolBuilder::new()
        .num_threads(THREADS.unwrap_or(0))
        .build()
        .expect("the thread pool starts");

    let start = Instant::now();
    pool.install(|| {
        sentences
            .par_iter()
            .for_each(|text| build_graph(&dictionary, text));
    });
    println!("Total wall time: {:?}", start.elapsed());
}

/// Parses `text` and builds its graph, or reports that it cannot parse.
fn build_graph(dictionary: &Dictionary<English>, text: &str) {
    let sentence = parse(dictionary, text);
    let Some(linkage) = sentence.linkage(LINKAGE_RANK) else {
        eprintln!("Cannot parse: {text}");
        return;
    };
    let mut graph = ConceptualGraph::from_linkage(&sentence, &linkage);
    graph.reduce();
    println!("{graph:#}");
}

/// `text` parsed with the options above.
fn parse<'d>(
    dictionary: &'d Dictionary<English>,
    text: &str,
) -> Sentence<'d, English> {
    let mut sentence =
        Sentence::new(dictionary, text).expect("the text has no NUL");
    sentence.set_linkage_limit(LINKAGE_LIMIT);
    if let Some(cost) = DISJUNCT_COST {
        sentence.set_disjunct_cost(cost);
    }
    if let Some(length) = SHORT_LENGTH {
        sentence.set_short_length(length);
    }
    if let Some(count) = MAX_NULL_COUNT {
        sentence.set_max_null_count(count);
    }
    sentence
        .parse()
        .expect("the sentence is short enough to parse");
    sentence
}
