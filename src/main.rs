//! Parses a sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

use std::ops::Range;
use std::time::Instant;

use conceptual_graphs::ConceptualGraph;
use link_grammar::english::English;
use link_grammar::{Dictionary, Linkage, Sentence};
use link_rules::{FromLinkage, LanguageRules};
use penn_treebank::{Bracket, Score, Tree};

/// The sentence to parse.
const TEXT: &str = "The US government's privately managed Hungarian \
                    American Enterprise Fund has invested 1 million \
                    Dollars in Hungary's first business that would \
                    establish automated teller machines nationwide.";

/// Stanza's constituency tree of `TEXT`, which counts as the true one.
const GOLD_TREE: &str =
    "(ROOT (S (NP (NP (DT The) (NNP US) (NN government) (POS 's)) (ADJP \
     (RB privately) (VBN managed)) (NNP Hungarian) (NNP American) (NNP \
     Enterprise) (NNP Fund)) (VP (VBZ has) (VP (VBN invested) (NP (QP \
     (CD 1) (CD million)) (NNS Dollars)) (PP (IN in) (NP (NP (NP (NNP \
     Hungary) (POS 's)) (JJ first) (NN business)) (SBAR (WHNP (WDT \
     that)) (S (VP (MD would) (VP (VB establish) (NP (JJ automated) (NN \
     teller) (NNS machines)) (ADVP (RB nationwide)))))))))) (. .)))";

fn main() {
    // Precompile the LazyLock, so the first run is normal.
    let _ = English::program();

    let gold =
        Tree::try_from(GOLD_TREE).expect("GOLD_TREE is a Penn tree");
    let spans = gold
        .word_spans(TEXT)
        .expect("GOLD_TREE's words are TEXT's words, in order");
    let gold = gold.brackets(&spans);

    let dictionary = Dictionary::new(English)
        .expect("the bundled English dictionary loads");
    let mut sentence =
        Sentence::new(&dictionary, TEXT).expect("the text has no NUL");
    sentence.set_disjunct_cost(1.0);
    let s = Instant::now();
    sentence
        .parse()
        .expect("the sentence is short enough to parse");
    println!("Parse Time: {:?}", s.elapsed());

    let m = Instant::now();
    let (index, linkage, score) = closest_linkage(&sentence, &gold)
        .expect("some linkage's tree parses");
    println!("Match Time: {:?}", m.elapsed());
    println!("linkage {index}, F1 {:.3}", score.f1());

    let mut graph = ConceptualGraph::from_linkage(&sentence, &linkage);
    graph.reduce();
    println!("{:#}", graph);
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
        let tree = match Tree::try_from(text.as_str()) {
            Ok(tree) => tree,
            // A word with a bracket in it, such as `(`, breaks link
            // grammar's tree.
            Err(error) => {
                eprintln!("linkage {index}: {error}");
                continue;
            }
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
