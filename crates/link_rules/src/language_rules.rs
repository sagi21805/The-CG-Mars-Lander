//! The rules that turn each language's linkages into a graph, and the
//! English rules, which live in `rules/english.rules`.

use std::sync::LazyLock;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::{English, Relation};
use link_grammar::{Language, Linkage};

use crate::Program;
use crate::vm::Matcher;

/// The rules that turn one language's linkages into a graph.
pub trait LanguageRules: Language {
    /// The language's compiled rules.
    fn program() -> &'static Program<Self::Relation>;

    /// Whether `word` denies something, as `not` does.
    fn negates(word: &str) -> bool;
}

/// Builds a graph with a language's rules.
#[ext(name = FromLinkage)]
pub impl<'l, L: LanguageRules> ConceptualGraph<'l, L> {
    /// The graph the rules of `L` build from `linkage`. Relations come
    fn from_linkage(linkage: &'l Linkage<'l, L>) -> Self {
        let mut graph = Self::default();
        if !linkage.words().any(|word| L::negates(word.text())) {
            Matcher::new(L::program(), linkage)
                .add_relations_to(&mut graph);
        }
        graph
    }
}

/// The English rules, compiled the first time a graph needs them.
static PROGRAM: LazyLock<Program<Relation>> = LazyLock::new(|| {
    Program::compile(include_str!("../rules/english.rules"))
        .unwrap_or_else(|error| panic!("english.rules:{error}"))
});

impl LanguageRules for English {
    fn program() -> &'static Program<Relation> { &PROGRAM }

    fn negates(word: &str) -> bool {
        // Link grammar keeps `don't` as one word.
        word.ends_with("n't")
            || matches!(
                word,
                "not" | "never" | "no" | "neither" | "nor" | "cannot"
            )
    }
}
