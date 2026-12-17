//! The names a concept's walk uses.

/// What a concept's walk names, its input and its outputs. A call
/// replaces each with a slot of the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConceptParameters {
    /// The caller's word, named by the concept's parameter.
    Parameter,
    /// `words`, the words that name the concept.
    Words,
    /// `quantity`, the words that count it.
    Quantity,
}

/// An output, `words` or `quantity`, by its name. The parameter has no
/// fixed name, so it never parses. The error gives the name back.
impl<'a> TryFrom<&'a str> for ConceptParameters {
    type Error = &'a str;

    fn try_from(name: &'a str) -> Result<Self, &'a str> {
        match name {
            "words" => Ok(Self::Words),
            "quantity" => Ok(Self::Quantity),
            _ => Err(name),
        }
    }
}
