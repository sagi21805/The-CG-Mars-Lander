//! The rules that turn each language's linkages into a graph, and the
//! English rules, which live in `rules/english.rules`.

use std::sync::LazyLock;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::{English, Relation};
use link_grammar::{Language, Linkage, Sentence};

use crate::Program;

/// The rules that turn one language's linkages into a graph.
pub trait LanguageRules: Language {
    /// The language's compiled rules.
    fn program() -> &'static Program<Self::Relation>;
}

/// Builds a graph with a language's rules.
#[ext(name = FromLinkage)]
pub impl<'l, L: LanguageRules> ConceptualGraph<'l, L> {
    /// The graph the rules of `L` build from `linkage`, a linkage of
    /// `sentence`. Relations come out as [`Program::relations`] orders
    /// them, grouped by rule in file order, then in link order.
    fn from_linkage(
        sentence: &'l Sentence<'l, L>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        let mut graph = Self::new(sentence);
        graph.add_relations(L::program().relations(linkage).into_iter());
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
}
