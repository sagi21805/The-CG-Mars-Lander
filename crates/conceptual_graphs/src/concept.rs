use std::fmt;

use link_grammar::{Language, Word};

/// A thing, an action or a property that the sentence mentions, with
/// what the sentence says about it. Its words are `W`s, which are link
/// grammar's [`Word`]s while its linkage lives, and `String`s after
/// [`Self::to_text`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Concept<W> {
    /// The words that name the concept, in sentence order, such as
    /// `has invested`.
    pub words: Vec<W>,
    pub context: Context<W>,
}

/// What the sentence says about one concept.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Context<W> {
    /// Whether the sentence denies the concept, as `eat` in "The girl
    /// doesn't eat pie".
    pub negated: bool,
    /// The words that count the concept, such as `five` in "five pies".
    /// Empty when the sentence doesn't count it.
    pub quantity: Vec<W>,
}

/// A word that a concept can hold.
pub trait WordText {
    /// The word without link grammar's marks, such as `dogs` for
    /// `dogs.n`.
    fn text(&self) -> &str;
}

impl<W: WordText> Concept<W> {
    /// The same concept with each word as its text, so it outlives its
    /// linkage.
    ///
    /// `dogs.n|five.n` -> `dogs|five`
    pub fn to_text(&self) -> Concept<String> {
        Concept {
            words: texts(&self.words),
            context: Context {
                negated: self.context.negated,
                quantity: texts(&self.context.quantity),
            },
        }
    }
}

/// Fuchs's tuple notation for one argument, such as `has-invested`,
/// `pies|five` or `!eat`.
impl<W: WordText> fmt::Display for Concept<W> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.context.negated {
            f.write_str("!")?;
        }
        f.write_str(&texts(&self.words).join("-"))?;
        if !self.context.quantity.is_empty() {
            write!(f, "|{}", texts(&self.context.quantity).join("-"))?;
        }
        Ok(())
    }
}

impl<L: Language> WordText for Word<'_, L> {
    fn text(&self) -> &str { Word::text(*self) }
}

impl WordText for String {
    fn text(&self) -> &str { self }
}

/// The text of each word.
fn texts<W: WordText>(words: &[W]) -> Vec<String> {
    words.iter().map(|word| word.text().to_owned()).collect()
}
