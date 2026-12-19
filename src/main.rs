//! Parses a sentence with link grammar's default options, picks the
//! linkage whose phrase structure is closest to stanza's tree of the same
//! sentence, and builds that linkage's conceptual graph.

use std::env;
use std::error::Error;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::English;
use link_grammar::{Dictionary, Linkage, Sentence};
use link_rules::FromLinkage;
use penn_treebank::{Phrases, Score, Span, Tree};

/// Parses the sentence given as the first argument, and compares its
/// linkages with stanza's tree of it, given as the second.
fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let (Some(text), Some(stanza_tree)) = (args.next(), args.next())
    else {
        return Err(
            "usage: the-cg-mars-lander SENTENCE STANZA_TREE".into()
        );
    };

    let stanza = Tree::try_from(stanza_tree.as_str())?;
    let gold = stanza.phrases(&text, &stanza.word_spans_in(&text)?);

    let dictionary = Dictionary::new(English)?;
    let mut sentence = Sentence::new(&dictionary, &text)?;
    sentence.parse()?;

    let (index, linkage, score) =
        closest_linkage(&sentence, &text, &gold).ok_or("no linkage")?;
    println!("linkage {index}, F1 {:.3}", score.f1());

    let mut graph = ConceptualGraph::from_linkage(&sentence, &linkage);
    graph.reduce();
    println!("{graph:#}");
    Ok(())
}

/// The linkage of `sentence`, whose text is `text`, whose phrases are
/// closest to `gold`, its position and its score. The linkages come
/// cheapest first, so on a tie the cheaper one wins.
fn closest_linkage<'s>(
    sentence: &'s Sentence,
    text: &str,
    gold: &Phrases,
) -> Option<(usize, Linkage<'s>, Score)> {
    let mut best: Option<(usize, Linkage, Score)> = None;
    for (index, linkage) in sentence.linkages().enumerate() {
        let Some(phrases) = linkage.phrases(text) else {
            continue;
        };
        let score = Score::new(gold, &phrases);
        // Strictly greater, so a tie keeps the earlier linkage.
        if best.as_ref().is_none_or(|(_, _, best)| score > *best) {
            best = Some((index, linkage, score));
        }
    }
    best
}

/// The phrases of a linkage, as link grammar's own tree of it gives them.
#[ext(name = LinkagePhrases)]
impl Linkage<'_> {
    /// The phrases of the linkage's tree, given the sentence's `text`, or
    /// `None` when that tree doesn't parse, as when a word holds a
    /// bracket.
    ///
    /// `(S (NP the (ADJP (ADVP privately) managed.v) firm.n) ..)`
    /// -> `S 0..31`, `NP 0..26`, `ADJP 4..21`, `ADVP 4..13`, ..
    fn phrases(&self, text: &str) -> Option<Phrases> {
        let printed = self.constituent_tree();
        let tree = Tree::try_from(printed.as_str()).ok()?;
        Some(tree.phrases(text, &self.word_spans()))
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
