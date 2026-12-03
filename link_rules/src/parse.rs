//! Reading a source one token at a time, after `syn::parse`.

use crate::error::{ErrorKind, SpannedError};
use crate::token::{Token, after_trivia, starts_token};

/// The unread text of a source. Each token is read when it is asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ParseStream<'s> {
    /// The whole file, which tokens borrow.
    source: &'s str,
    /// The byte where the unread text starts.
    offset: usize,
}

impl<'s> ParseStream<'s> {
    /// A stream at the start of `source`.
    pub(crate) fn new(source: &'s str) -> Self {
        Self { source, offset: 0 }
    }

    /// The byte where the next token starts.
    pub(crate) fn next_at(&self) -> usize {
        self.source.len() - self.rest().len()
    }

    /// Whether no token is left.
    pub(crate) fn is_empty(&self) -> bool { self.rest().is_empty() }

    /// Whether a `T` comes next.
    pub(crate) fn peek<T: Token<'s>>(&self) -> bool {
        let mut ahead = *self;
        ahead.eat::<T>()
    }

    /// Reads a `T` if one comes next.
    pub(crate) fn read<T: Token<'s>>(&mut self) -> Option<T> {
        let at = self.next_at();
        let (token, length) = T::lex(self.rest(), at)?;
        self.offset = at + length;
        Some(token)
    }

    /// Reads a `T` if one comes next, and says whether it did.
    pub(crate) fn eat<T: Token<'s>>(&mut self) -> bool {
        self.read::<T>().is_some()
    }

    /// Reads a `T`, or fails with [`Token::MISSING`].
    pub(crate) fn token<T: Token<'s>>(
        &mut self,
    ) -> Result<T, SpannedError> {
        self.read().ok_or_else(|| self.error(T::MISSING))
    }

    /// The error `kind` at the next token, or an unknown character if no
    /// token starts there.
    pub(crate) fn error(&self, kind: ErrorKind) -> SpannedError {
        let kind = match self.rest().chars().next() {
            Some(first) if !starts_token(self.rest()) => {
                ErrorKind::UnknownCharacter(first)
            }
            _ => kind,
        };
        SpannedError::new(self.next_at(), kind)
    }

    /// The unread text from the next token on.
    fn rest(&self) -> &'s str { after_trivia(&self.source[self.offset..]) }
}
