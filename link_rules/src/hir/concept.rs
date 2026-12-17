//! The fixed names a concept's walk uses.

/// `@origin`, the caller's word, where each of a concept's trips starts.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ConceptOrigin;

/// What a concept collects words into. A call adds each word saved to
/// it to the call's captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConceptOutput {
    /// `words`, the words that name the concept.
    Words,
    /// `quantity`, the words that count it.
    Quantity,
}

/// An output by its name. The error gives the name back.
impl<'a> TryFrom<&'a str> for ConceptOutput {
    type Error = &'a str;

    fn try_from(name: &'a str) -> Result<Self, &'a str> {
        match name {
            "words" => Ok(Self::Words),
            "quantity" => Ok(Self::Quantity),
            _ => Err(name),
        }
    }
}
