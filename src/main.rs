//! Builds the conceptual graph of each sentence, one at a time, from the
//! linkage closest to stanza's tree.

use std::error::Error;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Sentence};
use link_rules::FromLinkage;
use the_cg_mars_lander::{ClosestLinkage, StanzaServer};

fn main() -> Result<(), Box<dyn Error>> {
    let sentences = ["The US government's privately managed Hungarian \
                      American Enterprise Fund has invested 1 million \
                      Dollars in Hungary's first business that would \
                      establish automated teller machines nationwide."];

    let mut stanza = StanzaServer::start()?;
    let dictionary = Dictionary::new(English)?;
    for text in sentences {
        println!("{text}");
        let tree = stanza.tree(text)?;
        let mut sentence = Sentence::new(&dictionary, text)?;
        let (_, linkage, _) = sentence.closest_linkage(text, &tree)?;
        println!("{:#}", ConceptualGraph::from_linkage(&linkage));
    }
    Ok(())
}
