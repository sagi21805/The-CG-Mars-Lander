//! Parses a sentence with link grammar and prints its conceptual graph.

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Sentence};
use link_rules::FromLinkage;

fn main() {
    let text = "A girl eats pie";
    let dictionary = Dictionary::new(English)
        .expect("the bundled English dictionary loads");
    let mut sentence =
        Sentence::new(&dictionary, text).expect("the text has no NUL");
    sentence
        .parse()
        .expect("the sentence is short enough to parse");
    let linkage = sentence.linkage(0).expect("the sentence parses");
    let mut graph = ConceptualGraph::from_linkage(&sentence, &linkage);
    graph.reduce();
    println!("Graph: {graph:#}");
}
