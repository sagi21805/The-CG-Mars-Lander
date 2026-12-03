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

/// A type for each punctuation mark, and the list of them all.
macro_rules! marks {
    ($($name:ident = $mark:literal;)*) => {
        $(
            #[doc = concat!("`", $mark, "`")]
            #[derive(Debug, Clone, Copy)]
            pub(crate) struct $name;

            impl Token<'_> for $name {
                const MISSING: ErrorKind = ErrorKind::ExpectedMark($mark);

                fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
                    text.starts_with($mark).then_some((Self, $mark.len()))
                }
            }
        )*

        /// Every punctuation mark.
        const MARKS: &[&str] = &[$($mark),*];
    };
}

/// A type for each keyword, and the list of them all.
macro_rules! keywords {
    ($($name:ident = $keyword:literal;)*) => {
        $(
            #[doc = concat!("`", $keyword, "`")]
            #[derive(Debug, Clone, Copy)]
            pub(crate) struct $name;

            impl Token<'_> for $name {
                const MISSING: ErrorKind =
                    ErrorKind::ExpectedMark($keyword);

                fn lex(text: &str, _: usize) -> Option<(Self, usize)> {
                    (lowercase_word(text)? == $keyword)
                        .then_some((Self, $keyword.len()))
                }
            }
        )*

        /// Every reserved word.
        const KEYWORDS: &[&str] = &[$($keyword),*];
    };
}

marks! {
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

keywords! {
    On = "on";
    Concept = "concept";
}

/// The type of a mark or keyword, written as itself, as `syn::Token!` is.
/// Delimiters can't be written alone in a macro, so they go by name.
macro_rules! Token {
    (=>) => {
        $crate::token::FatArrow
    };
    (->) => {
        $crate::token::Arrow
    };
    (.L) => {
        $crate::token::DotLeft
    };
    (.R) => {
        $crate::token::DotRight
    };
    (:) => {
        $crate::token::Colon
    };
    (;) => {
        $crate::token::Semicolon
    };
    (,) => {
        $crate::token::Comma
    };
    (|) => {
        $crate::token::Pipe
    };
    (^) => {
        $crate::token::Caret
    };
    (@) => {
        $crate::token::At
    };
    (?) => {
        $crate::token::Question
    };
    (*) => {
        $crate::token::Star
    };
    (+) => {
        $crate::token::Plus
    };
    (on) => {
        $crate::token::On
    };
    (concept) => {
        $crate::token::Concept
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

/// An uppercase word with its subscript and at most one `!`, such as
/// `MVp!` or `Agent`. The parser decides whether it's a link or a
/// relation.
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
            leading(text, |c| c.is_ascii_alphanumeric() || c == '*').len();
        let length =
            letters + usize::from(text[letters..].starts_with('!'));
        let word = &text[..length];
        Some((Self { text: word, at }, length))
    }
}

/// Digits, such as the `3` in `{1,3}`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Digits<'s> {
    /// The digits, borrowed from the source.
    pub text: &'s str,
    /// The byte where they start.
    pub at: usize,
}

impl<'s> Token<'s> for Digits<'s> {
    const MISSING: ErrorKind = ErrorKind::Expected("a number");

    fn lex(text: &'s str, at: usize) -> Option<(Self, usize)> {
        let digits = leading(text, |c| c.is_ascii_digit());
        (!digits.is_empty())
            .then_some((Self { text: digits, at }, digits.len()))
    }
}

/// Drops the whitespace and `//` comments that start `text`.
pub(crate) fn after_trivia(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        let Some(comment) = text.strip_prefix("//") else {
            return text;
        };
        text = comment.find('\n').map_or("", |end| &comment[end..]);
    }
}

/// Whether some token starts `text`.
pub(crate) fn starts_token(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphanumeric())
        || MARKS.iter().any(|mark| text.starts_with(mark))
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
