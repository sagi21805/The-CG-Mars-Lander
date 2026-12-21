//! Reading a tree one token at a time, after `syn::parse`.

use super::token::{CloseParen, RootStart, Token};
use crate::error::{ErrorKind, ParseError};

/// A piece of syntax that reads itself from a stream.
pub(crate) trait Parse<'s>: Sized {
    /// Reads one from the start of `input`.
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError>;
}

impl<'s, T: Token<'s>> Parse<'s> for T {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        input.token()
    }
}

/// A `T` if one starts here, read on a fork of the stream. `None` when
/// the `T`'s error is at the byte it started from, so it failed before
/// reading a token, and its error when the error is further on, because
/// the `T` had started, even when it read on a fork of its own.
///
/// `(NP (DT a))` -> `Some(Phrase)`, `(DT a)` -> `None`
impl<'s, T: Parse<'s>> Parse<'s> for Option<T> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        let mut fork = *input;
        match fork.parse() {
            Ok(value) => {
                *input = fork;
                Ok(Some(value))
            }
            // A `T` that reads through an `Option` of its own, as `Tree`
            // does, reads on a fork that moves `fork` only on success, so
            // `fork` alone can't say whether the `T` had started.
            Err(error) if error.at == input.offset() => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// The unread text of a tree. Each token is read when it is asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ParseStream<'s> {
    /// The whole string, which tokens borrow.
    source: &'s str,
    /// The byte where the next token starts, past any whitespace.
    offset: usize,
}

impl<'s> ParseStream<'s> {
    /// A stream at the first token of `source`.
    pub(crate) fn new(source: &'s str) -> Self {
        let mut stream = Self { source, offset: 0 };
        stream.advance(0);
        stream
    }

    /// Moves past `length` bytes, then past the whitespace after them.
    fn advance(&mut self, length: usize) {
        let after = self.source[self.offset + length..].trim_start();
        self.offset = self.source.len() - after.len();
    }

    /// The byte where the next token starts.
    pub(crate) fn offset(&self) -> usize { self.offset }

    /// Whether no token is left.
    pub(crate) fn is_empty(&self) -> bool { self.rest().is_empty() }

    /// Reads a `T` if one comes next.
    pub(crate) fn read<T: Token<'s>>(&mut self) -> Option<T> {
        let (token, length) = T::lex(self.rest(), self.offset)?;
        self.advance(length);
        Some(token)
    }

    /// Reads a `T`, or fails with [`Token::MISSING`].
    pub(crate) fn token<T: Token<'s>>(&mut self) -> Result<T, ParseError> {
        self.read().ok_or_else(|| self.error(T::MISSING))
    }

    /// Reads a `T`.
    pub(crate) fn parse<T: Parse<'s>>(&mut self) -> Result<T, ParseError> {
        T::parse(self)
    }

    /// The error `kind` at the next token.
    pub(crate) fn error(&self, kind: ErrorKind) -> ParseError {
        ParseError::new(self.offset, kind)
    }

    /// The unread text from the next token on.
    fn rest(&self) -> &'s str { &self.source[self.offset..] }
}

/// The `T` in `source`, with nothing after it, as `syn::parse_str`.
pub(crate) fn parse_str<'s, T: Parse<'s>>(
    source: &'s str,
) -> Result<T, ParseError> {
    let mut input = ParseStream::new(source);
    let value = input.parse()?;
    if !input.is_empty() {
        return Err(input.error(ErrorKind::Expected("the end")));
    }
    Ok(value)
}

/// `(ROOT` T `)`
pub(crate) struct Rooted<T>(pub T);

impl<'s, T: Parse<'s>> Parse<'s> for Rooted<T> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, ParseError> {
        input.parse::<RootStart>()?;
        let inner = input.parse()?;
        input.parse::<CloseParen>()?;
        Ok(Self(inner))
    }
}
