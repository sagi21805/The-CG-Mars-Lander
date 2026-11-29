use conceptual_graphs::ConceptualGraph;
use extend::ext;
use link_grammar::{Language, Linkage, Sentence};

/// The rules that turn one language's linkages into a graph.
pub trait LanguageRules: Language {
    /// Adds the relations the language's rules find in `linkage`.
    fn add_linkage<'l>(
        graph: &mut ConceptualGraph<'l, Self>,
        linkage: &'l Linkage<'l, Self>,
    );
}

/// Builds a graph with a language's rules.
#[ext(name = FromLinkage)]
pub impl<'l, L: LanguageRules> ConceptualGraph<'l, L> {
    /// The graph the rules of `L` build from `linkage`, a linkage of
    /// `sentence`. Each rule tries every link. Relations come out grouped
    /// by rule, in the order the language calls its rules, and in link
    /// order within a rule.
    fn from_linkage(
        sentence: &'l Sentence<'l, L>,
        linkage: &'l Linkage<'l, L>,
    ) -> Self {
        let mut graph = Self::new(sentence);
        L::add_linkage(&mut graph, linkage);
        graph
    }
}
