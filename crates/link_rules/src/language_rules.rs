//! The rules that turn each language's linkages into a graph, and the
//! English rules, which live in `rules/english.rules`.

use std::sync::LazyLock;

use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::english::{English, Relation};
use link_grammar::{Language, LinkLabel, LinkSide, Linkage};

use crate::Program;
use crate::vm::Matcher;

/// The rules that turn one language's linkages into a graph.
pub trait LanguageRules: Language {
    /// The language's compiled rules.
    fn program() -> &'static Program<Self::Relation>;

    /// Whether `word` denies something, as `not` does.
    fn negates(word: &str) -> bool;

    /// The end of a link whose word is meant by `word`, the word at the
    /// link's other end. `None` when `word` only stands for itself.
    ///
    /// `SJl`, `and` -> the left end, `dogs` in "dogs and cats"
    fn meant_end(
        label: LinkLabel<Self::Relation>,
        word: &str,
    ) -> Option<LinkSide>;

    /// Whether what the sentence says of `word` holds for each word it
    /// means, as for `and`, but not for `or`.
    fn means_each(word: &str) -> bool;
}

/// Builds a graph with a language's rules.
#[ext(name = FromLinkage)]
pub impl<'l, L: LanguageRules> ConceptualGraph<'l, L> {
    /// The graph the rules of `L` build from `linkage`. Relations come
    /// grouped by rule in file order, then in link order. A sentence with
    /// a word that [negates](LanguageRules::negates) has no relations.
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

    fn meant_end(
        label: LinkLabel<Relation>,
        word: &str,
    ) -> Option<LinkSide> {
        match label.relation {
            // A conjunction and a member of its list. The first letter
            // says on which side the member is.
            Relation::SJ
            | Relation::VJ
            | Relation::AJ
            | Relation::MJ
            | Relation::RJ => match label.subscript.get(0) {
                Some('l') => Some(LinkSide::Left),
                Some('r') => Some(LinkSide::Right),
                _ => None,
            },
            // A noun and the pronoun of its clause, `MXsr` or `MXpr`.
            Relation::MX => (label.subscript.get(1) == Some('r')
                && matches!(word, "which" | "who" | "whom"))
            .then_some(LinkSide::Left),
            _ => None,
        }
    }

    fn means_each(word: &str) -> bool {
        matches!(word, "and" | "&" | "," | "which" | "who" | "whom")
    }
}
