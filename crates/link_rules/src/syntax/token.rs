//! The words and marks of the rule language, one type each. Whitespace and
//! `//` comments may come between any two.

use crate::error::ErrorKind;

/// One word or mark of the grammar.
pub(crate) trait Token<'s>: Sized {
    /// The error when it is missing, such as ``expected `;` ``.
    const MISSING: ErrorKind;

    /// The token at the start of `text`, which begins at the byte `at` of
    /// the source, and its length.
    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)>;
}

/// A type for each token written as `$text`, which `$starts` finds at the
/// start of the source, and the list `$all` of them.
macro_rules! tokens {
    ($all:ident, $starts:ident; $($name:ident = $text:literal;)*) => {
        $(
            #[doc = concat!("`", $text, "`")]
            #[derive(Debug, Clone, Copy)]
            pub(crate) struct $name;

            impl Token<'_> for $name {
                const MISSING: ErrorKind = ErrorKind::ExpectedMark($text);

                fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
                    $starts(text, $text).then_some((Self, $text.len()))
                }
            }
        )*

        #[doc = concat!("Every token `", stringify!($starts), "` finds.")]
        const $all: &[&str] = &[$($text),*];
    };
}

tokens! {
    MARKS, starts_with_mark;
    FatArrow = "=>";
    Arrow = "->";
    DotLeft = ".L";
    DotRight = ".R";
    Colon = ":";
    Semicolon = ";";
    Comma = ",";
    Pipe = "|";
    Caret = "^";
    At = "@";
    Question = "?";
    Star = "*";
    Plus = "+";
    OpenParen = "(";
    CloseParen = ")";
    OpenBracket = "[";
    CloseBracket = "]";
    OpenBrace = "{";
    CloseBrace = "}";
}

tokens! {
    KEYWORDS, starts_with_keyword;
    Concept = "concept";
    Unless = "unless";
}

/// The type of a mark or keyword, written as itself, as `syn::Token!` is.
/// Delimiters can't be written alone in a macro, so they go by name.
macro_rules! Token {
    (=>) => {
        $crate::syntax::token::FatArrow
    };
    (->) => {
        $crate::syntax::token::Arrow
    };
    (.L) => {
        $crate::syntax::token::DotLeft
    };
    (.R) => {
        $crate::syntax::token::DotRight
    };
    (:) => {
        $crate::syntax::token::Colon
    };
    (;) => {
        $crate::syntax::token::Semicolon
    };
    (,) => {
        $crate::syntax::token::Comma
    };
    (|) => {
        $crate::syntax::token::Pipe
    };
    (^) => {
        $crate::syntax::token::Caret
    };
    (@) => {
        $crate::syntax::token::At
    };
    (?) => {
        $crate::syntax::token::Question
    };
    (*) => {
        $crate::syntax::token::Star
    };
    (+) => {
        $crate::syntax::token::Plus
    };
    (concept) => {
        $crate::syntax::token::Concept
    };
    (unless) => {
        $crate::syntax::token::Unless
    };
}

/// A lowercase word that isn't a keyword, such as `head`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ident<'s> {
    /// The word, borrowed from the source.
    pub text: &'s str,
    /// The byte where it starts.
    pub at: usize,
}

impl<'s> Token<'s> for Ident<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a name");

    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)> {
        let word = lowercase_word(text)
            .filter(|word| !KEYWORDS.contains(word))?;
        Some((Self { text: word, at }, word.len()))
    }
}

/// An uppercase word with its subscript of letters and `*`, and at most
/// one `!`, such as `MVp!` or `Agent`. The parser decides whether it's a
/// link or a relation.
#[derive(Debug, Clone, Copy)]
pub(crate) struct UpperWord<'s> {
    /// The word, borrowed from the source.
    pub text: &'s str,
    /// The byte where it starts.
    pub at: usize,
}

impl<'s> Token<'s> for UpperWord<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a link");

    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)> {
        if !text.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        let letters =
            leading(text, |c| c.is_ascii_alphabetic() || c == '*').len();
        let length =
            letters + usize::from(text[letters..].starts_with('!'));
        let word = &text[..length];
        Some((Self { text: word, at }, length))
    }
}

/// A word of the sentence in quotes, such as `"by"`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct QuotedWord<'s> {
    /// The word without its quotes, borrowed from the source.
    pub text: &'s str,
}

impl<'s> Token<'s> for QuotedWord<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a word in quotes");

    fn lex(text: &'s str, _: usize) -> Option<(Self, usize)> {
        let (word, _) = text.strip_prefix('"')?.split_once('"')?;
        Some((Self { text: word }, word.len() + 2))
    }
}

/// Drops the whitespace and `//` comments that start `text`.
pub(crate) fn after_trivia(text: &str) -> &str {
    let mut text = text.trim_start();
    while let Some(comment) = text.strip_prefix("//") {
        let end = comment.find('\n').unwrap_or(comment.len());
        text = comment[end..].trim_start();
    }
    text
}

/// Whether some token starts `text`.
pub(crate) fn starts_token(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '"')
        || MARKS.iter().any(|mark| text.starts_with(mark))
}

/// Whether the mark `mark` starts `text`.
fn starts_with_mark(text: &str, mark: &str) -> bool {
    text.starts_with(mark)
}

/// Whether the word `keyword` starts `text`, so `concept` starts
/// `concept:` but not `concepts`.
fn starts_with_keyword(text: &str, keyword: &str) -> bool {
    lowercase_word(text) == Some(keyword)
}

/// The name or keyword that starts `text`, if one does.
fn lowercase_word(text: &str) -> Option<&str> {
    text.starts_with(|c: char| c.is_ascii_lowercase()).then(|| {
        leading(text, |c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
        })
    })
}

/// The longest start of `text` whose characters all satisfy `belongs`.
fn leading(text: &str, belongs: impl Fn(char) -> bool) -> &str {
    let end = text.find(|c| !belongs(c)).unwrap_or(text.len());
    &text[..end]
}
