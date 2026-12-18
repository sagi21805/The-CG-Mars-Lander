//! Parses sentences with link grammar's default options and builds their
//! conceptual graphs, one after the other.

use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Sentence};
use link_rules::{FromLinkage, LanguageRules};

/// The sentences to parse, one per line.
const TEXT: &str = "The US government's privately managed Hungarian \
                    American Enterprise Fund has invested 1 million \
                    Dollars in Hungary's first business that would \
                    establish automated teller machines nationwide.";

/// The widest the printed linkage diagram may be, in characters.
const DIAGRAM_WIDTH: usize = 8000;

fn main() {
    // Precompile the LazyLock, so the first run is normal.
    let _ = English::program();

    let dictionary = Dictionary::new(English)
        .expect("the bundled English dictionary loads");
    for text in TEXT.lines().filter(|line| !line.is_empty()) {
        let mut sentence =
            Sentence::new(&dictionary, text).expect("the text has no NUL");
        sentence.set_disjunct_cost(1.0);
        let s = Instant::now();
        sentence
            .parse()
            .expect("the sentence is short enough to parse");
        println!("Parse Time: {:?}", s.elapsed());

        for linkage in sentence.linkages().take(100) {
            // println!("{}", linkage.diagram(DIAGRAM_WIDTH));
            let g = Instant::now();
            let mut graph =
                ConceptualGraph::from_linkage(&sentence, &linkage);
            graph.reduce();
            println!("Graph Time: {:?}", g.elapsed());
            // println!("{graph:#}");
        }
    }
}
