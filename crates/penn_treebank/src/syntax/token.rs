//! The brackets, labels and words of a tree, one type each. Whitespace
//! may come between any two.

use crate::error::ErrorKind;
use crate::tag::PhraseTag;
use crate::tree::LinkWord;

/// One bracket, label or word.
pub(crate) trait Token<'s>: Sized {
    /// The error when it is missing, such as ``expected `)` ``.
    const MISSING: ErrorKind;

    /// The token at the start of `text`, which begins at the byte `at` of
    /// the source, and its length.
    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)>;
}

/// `(`
#[derive(Debug, Clone, Copy)]
pub(crate) struct OpenParen;

impl Token<'_> for OpenParen {
    const MISSING: ErrorKind = ErrorKind::ExpectedMark("(");

    fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
        text.starts_with('(').then_some((Self, 1))
    }
}

/// `)`
#[derive(Debug, Clone, Copy)]
pub(crate) struct CloseParen;

impl Token<'_> for CloseParen {
    const MISSING: ErrorKind = ErrorKind::ExpectedMark(")");

    fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
        text.starts_with(')').then_some((Self, 1))
    }
}

/// A tag as written, such as `NNS` or `-LRB-`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Label<'s> {
    /// The tag, borrowed from the source.
    pub text: &'s str,
    /// The byte where it starts.
    pub at: usize,
}

impl<'s> Token<'s> for Label<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a tag");

    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)> {
        let label = label(text);
        (!label.is_empty())
            .then_some((Self { text: label, at }, label.len()))
    }
}

/// `(` and a phrase's tag, such as `(NP`. They are one token, so `(NN`,
/// which starts a word, fails before any token is read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PhraseStart(pub PhraseTag);

impl Token<'_> for PhraseStart {
    const MISSING: ErrorKind = ErrorKind::Expected("a phrase");

    fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
        let label = label(text.strip_prefix('(')?);
        let tag = PhraseTag::try_from(label).ok()?;
        Some((Self(tag), 1 + label.len()))
    }
}

/// `(ROOT`
#[derive(Debug, Clone, Copy)]
pub(crate) struct RootStart;

impl Token<'_> for RootStart {
    const MISSING: ErrorKind = ErrorKind::ExpectedMark("(ROOT");

    fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
        let label = label(text.strip_prefix('(')?);
        (label == "ROOT").then_some((Self, 1 + label.len()))
    }
}

/// A word, up to its `)`. It may hold a space, and never a bracket,
/// because stanza prints those as `-LRB-` and `-RRB-`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Text<'s>(pub &'s str);

impl<'s> Token<'s> for Text<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a word");

    fn lex(text: &'s str, _: usize) -> Option<(Self, usize)> {
        let end = text.find(')').unwrap_or(text.len());
        let word = &text[..end];
        (!word.is_empty()).then_some((Self(word), end))
    }
}

/// Link grammar writes a word without brackets or a tag, such as `US.l`.
/// It ends at a space or a bracket.
impl<'s> Token<'s> for LinkWord<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a word");

    fn lex(text: &'s str, _: usize) -> Option<(Self, usize)> {
        let word = label(text);
        (!word.is_empty()).then_some((Self(word), word.len()))
    }
}

/// The label that starts `text`, up to a space or a bracket.
fn label(text: &str) -> &str {
    let end = text
        .find(|c: char| c.is_whitespace() || c == '(' || c == ')')
        .unwrap_or(text.len());
    &text[..end]
}
