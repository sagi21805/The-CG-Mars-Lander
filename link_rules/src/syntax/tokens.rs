//! The token stream the parser reads.

use super::error::SyntaxErrorKind;
use super::lexer::{Lexer, Token, TokenKind};
use super::parse::Parse;
use crate::error::{CompileError, Position};

/// The tokens of a file, read from left to right.
pub(super) struct Tokens<'s> {
    /// The whole file, for error positions.
    source: &'s str,
    /// Every token. The last one is `TokenKind::End`.
    tokens: Vec<Token<'s>>,
    /// The index of the next unread token. It stops at `End`.
    next: usize,
}

impl<'s> Tokens<'s> {
    /// Fails if some character starts no token.
    pub(super) fn new(source: &'s str) -> Result<Self, CompileError> {
        Ok(Self {
            source,
            tokens: Lexer::new(source).tokens()?,
            next: 0,
        })
    }

    /// The next token, left unread.
    pub(super) fn peek(&self) -> Token<'s> { self.tokens[self.next] }

    /// Reads the next token. Not named `next`, which Clippy keeps for
    /// iterators.
    pub(super) fn advance(&mut self) -> Token<'s> {
        let token = self.peek();
        if token.kind != TokenKind::End {
            self.next += 1;
        }
        token
    }

    /// Reads a token of `kind` if it comes next, for optional parts such
    /// as `->`.
    pub(super) fn take_if(&mut self, kind: TokenKind<'static>) -> bool {
        let found = self.peek().kind == kind;
        if found {
            self.advance();
        }
        found
    }

    /// Reads the punctuation mark `kind`, or fails with ``expected `;` ``.
    pub(super) fn expect(
        &mut self,
        kind: TokenKind<'static>,
    ) -> Result<(), CompileError> {
        if self.take_if(kind) {
            return Ok(());
        }
        Err(self.error(
            self.peek(),
            SyntaxErrorKind::ExpectedMark(kind.text()),
        ))
    }

    /// Reads any piece of syntax.
    pub(super) fn parse<T: Parse<'s>>(
        &mut self,
    ) -> Result<T, CompileError> {
        T::parse(self)
    }

    /// One or more `T`s with `separator` between them.
    pub(super) fn separated<T: Parse<'s>>(
        &mut self,
        separator: TokenKind<'static>,
    ) -> Result<Vec<T>, CompileError> {
        let mut items = vec![self.parse()?];
        while self.take_if(separator) {
            items.push(self.parse()?);
        }
        Ok(items)
    }

    /// "expected {what}" at `found`.
    pub(super) fn expected(
        &self,
        what: &'static str,
        found: Token<'s>,
    ) -> CompileError {
        self.error(found, SyntaxErrorKind::Expected(what))
    }

    /// The error `kind` at `found`.
    pub(super) fn error(
        &self,
        found: Token<'s>,
        kind: SyntaxErrorKind,
    ) -> CompileError {
        CompileError::new(
            Position::at(self.source, found.span.start),
            kind,
        )
    }
}
