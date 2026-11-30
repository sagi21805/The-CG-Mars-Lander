//! What translation finds wrong with a well formed rules file.

/// Why a well formed file still can't be compiled.
#[derive(Debug, thiserror::Error)]
pub(crate) enum HirErrorKind {
    /// No relation of the language has this link code.
    #[error("no link is named `{0}`")]
    UnknownLink(String),
    /// No fragment has this name.
    #[error("no fragment is named `{0}`")]
    UnknownFragment(String),
    /// No concept has this name.
    #[error("no concept is named `{0}`")]
    UnknownConcept(String),
    /// `ConceptualRelation` has no such variant.
    #[error("no relation is named `{0}`")]
    UnknownRelation(String),
    /// The fragment uses itself, directly or through others.
    #[error("the fragment `{0}` uses itself")]
    RecursiveFragment(String),
    /// Two rules, fragments or concepts share this name.
    #[error("`{0}` is declared twice")]
    DuplicateName(String),
    /// The relation joins a different number of concepts.
    #[error("`{relation}` joins {expected} concepts")]
    ArgumentCount {
        /// The relation as written.
        relation: String,
        /// The number of concepts it joins.
        expected: usize,
    },
    /// The name may be used before any word is saved to it.
    #[error("`{0}` may be used before it is saved")]
    UnsavedName(String),
    /// The concept can finish without saving `words`.
    #[error("the concept `{0}` may not save `words`")]
    ConceptWithoutWords(String),
    /// A concept names something other than its parameter, `words` and
    /// `quantity`.
    #[error(
        "a concept names only `{parameter}`, `words` and `quantity`, not \
         `{name}`"
    )]
    UnknownConceptName {
        /// The name as written.
        name: String,
        /// The concept's parameter.
        parameter: String,
    },
    /// A concept starts a trip from `^`, which only rules have.
    #[error("a concept has no starting link, so it can't use `^`")]
    AnchorInConcept,
}
