//! What the parser finds wrong with a rules file.

/// What the parser found wrong.
#[derive(Debug, thiserror::Error)]
pub(crate) enum SyntaxErrorKind {
    /// The text doesn't match the grammar.
    #[error("expected {0}")]
    Expected(
        /// What may come next, such as "a link".
        &'static str,
    ),
    /// A punctuation mark is missing.
    #[error("expected `{0}`")]
    ExpectedMark(
        /// The mark, such as `;`.
        &'static str,
    ),
    /// A character that starts no token, such as `%` or a lone `-`.
    #[error("unexpected `{0}`")]
    UnknownCharacter(char),
    /// A longer subscript would panic in `Subscript::new`.
    #[error("a link subscript has at most 9 positions")]
    SubscriptTooLong,
    /// A repetition count overflows.
    #[error("the number doesn't fit in 32 bits")]
    NumberTooLarge,
    /// A range such as `{3,1}`.
    #[error("a repetition's maximum is below its minimum")]
    EmptyRepetition,
}
