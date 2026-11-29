//! Cuts a rules file into tokens, skipping whitespace and `//` comments.

use std::range::Range;

use super::error::SyntaxErrorKind;
use crate::error::{CompileError, Position};

/// Each punctuation mark and its text. Longer marks come first, so `=>`
/// isn't read as `=`.
const PUNCTUATION: &[(&str, TokenKind<'static>)] = &[
    ("=>", TokenKind::FatArrow),
    ("->", TokenKind::Arrow),
    (".L", TokenKind::Left),
    (".R", TokenKind::Right),
    ("=", TokenKind::Equals),
    (":", TokenKind::Colon),
    (";", TokenKind::Semicolon),
    (",", TokenKind::Comma),
    ("|", TokenKind::Pipe),
    ("^", TokenKind::Caret),
    ("@", TokenKind::At),
    ("?", TokenKind::Question),
    ("*", TokenKind::Star),
    ("+", TokenKind::Plus),
    ("(", TokenKind::OpenParen),
    (")", TokenKind::CloseParen),
    ("[", TokenKind::OpenBracket),
    ("]", TokenKind::CloseBracket),
    ("{", TokenKind::OpenBrace),
    ("}", TokenKind::CloseBrace),
];

/// One word or punctuation mark of the grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TokenKind<'s> {
    /// A lowercase word, such as `aux`, that isn't a keyword.
    Name(&'s str),
    /// An uppercase word with its subscript and `!`, such as `MVp` or
    /// `Agent`. The parser decides whether it's a link or a relation.
    Upper(&'s str),
    /// Digits, such as the `3` in `{1,3}`.
    Number(&'s str),
    /// `on`
    On,
    /// `concept`
    Concept,
    /// `=>`
    FatArrow,
    /// `->`
    Arrow,
    /// `.L`
    Left,
    /// `.R`
    Right,
    /// `=`
    Equals,
    /// `:`
    Colon,
    /// `;`
    Semicolon,
    /// `,`
    Comma,
    /// `|`
    Pipe,
    /// `^`
    Caret,
    /// `@`
    At,
    /// `?`
    Question,
    /// `*`
    Star,
    /// `+`
    Plus,
    /// `(`
    OpenParen,
    /// `)`
    CloseParen,
    /// `[`
    OpenBracket,
    /// `]`
    CloseBracket,
    /// `{`
    OpenBrace,
    /// `}`
    CloseBrace,
    /// The end of the file.
    End,
}

impl TokenKind<'static> {
    /// How a punctuation mark is written.
    pub(super) fn text(self) -> &'static str {
        PUNCTUATION
            .iter()
            .find_map(|&(text, kind)| (kind == self).then_some(text))
            .expect("only punctuation marks are asked for their text")
    }
}

/// A token and where it is.
#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'s> {
    /// What was read.
    pub kind: TokenKind<'s>,
    /// Its byte range, for errors and the AST's spans.
    pub span: Range<usize>,
}

/// Reads the tokens of a source from left to right.
pub(super) struct Lexer<'s> {
    /// The whole file, which tokens borrow.
    source: &'s str,
    /// The byte where the unread text starts.
    offset: usize,
}

impl<'s> Lexer<'s> {
    /// A lexer at the start of `source`.
    pub(super) fn new(source: &'s str) -> Self {
        Self { source, offset: 0 }
    }

    /// Every token of the source. The last one is `TokenKind::End`.
    pub(super) fn tokens(
        mut self,
    ) -> Result<Vec<Token<'s>>, CompileError> {
        let mut tokens = Vec::new();
        loop {
            let token = self.token()?;
            tokens.push(token);
            if token.kind == TokenKind::End {
                return Ok(tokens);
            }
        }
    }

    /// Reads the next token.
    fn token(&mut self) -> Result<Token<'s>, CompileError> {
        let rest = after_trivia(&self.source[self.offset..]);
        let start = self.source.len() - rest.len();
        let (kind, length) = match rest.chars().next() {
            None => (TokenKind::End, 0),
            Some('a'..='z') => lowercase_word(rest),
            Some('A'..='Z') => uppercase_word(rest),
            Some('0'..='9') => number(rest),
            Some(first) => punctuation(rest).ok_or_else(|| {
                CompileError::new(
                    Position::at(self.source, start),
                    SyntaxErrorKind::UnknownCharacter(first),
                )
            })?,
        };
        self.offset = start + length;
        Ok(Token {
            kind,
            span: Range {
                start,
                end: self.offset,
            },
        })
    }
}

/// Drops the whitespace and `//` comments that start `text`.
fn after_trivia(mut text: &str) -> &str {
    loop {
        text = text.trim_ascii_start();
        let Some(comment) = text.strip_prefix("//") else {
            return text;
        };
        text = comment.find('\n').map_or("", |end| &comment[end..]);
    }
}

/// The name or keyword that starts `text`, and its length.
fn lowercase_word(text: &str) -> (TokenKind<'_>, usize) {
    let word = leading(text, |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'
    });
    let kind = match word {
        "on" => TokenKind::On,
        "concept" => TokenKind::Concept,
        name => TokenKind::Name(name),
    };
    (kind, word.len())
}

/// The uppercase word that starts `text`, and its length. It takes at most
/// one `!`.
fn uppercase_word(text: &str) -> (TokenKind<'_>, usize) {
    let letters =
        leading(text, |c| c.is_ascii_alphanumeric() || c == '*').len();
    let length = letters + usize::from(text[letters..].starts_with('!'));
    (TokenKind::Upper(&text[..length]), length)
}

/// The digits that start `text`, and their length.
fn number(text: &str) -> (TokenKind<'_>, usize) {
    let digits = leading(text, |c| c.is_ascii_digit());
    (TokenKind::Number(digits), digits.len())
}

/// The punctuation mark that starts `text`, if one does, and its length.
fn punctuation(text: &str) -> Option<(TokenKind<'static>, usize)> {
    PUNCTUATION.iter().find_map(|&(mark, kind)| {
        text.starts_with(mark).then_some((kind, mark.len()))
    })
}

/// The longest start of `text` whose characters all satisfy `belongs`.
fn leading(text: &str, belongs: impl Fn(char) -> bool) -> &str {
    let end = text.find(|c| !belongs(c)).unwrap_or(text.len());
    &text[..end]
}
