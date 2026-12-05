//! Reading a source one token at a time, after `syn::parse`.

use std::marker::PhantomData;

use crate::error::{ErrorKind, SpannedError};
use crate::token::{
    CloseBrace, CloseBracket, CloseParen, OpenBrace, OpenBracket,
    OpenParen, Token, after_trivia, starts_token,
};

/// A piece of syntax that reads itself from a stream.
pub(crate) trait Parse<'s>: Sized {
    /// Reads one from the start of `input`.
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError>;
}

impl<'s, T: Token<'s>> Parse<'s> for T {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        input.token()
    }
}

/// The unread text of a source. Each token is read when it is asked for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ParseStream<'s> {
    /// The whole file, which tokens borrow.
    source: &'s str,
    /// The byte where the next token starts, past any whitespace and
    /// comments.
    offset: usize,
}

impl<'s> ParseStream<'s> {
    /// A stream at the first token of `source`.
    pub(crate) fn new(source: &'s str) -> Self {
        let mut stream = Self { source, offset: 0 };
        stream.advance(0);
        stream
    }

    /// Moves past `length` bytes, then past the trivia after them.
    fn advance(&mut self, length: usize) {
        let after = &self.source[self.offset + length..];
        self.offset = self.source.len() - after_trivia(after).len();
    }

    /// The byte where the next token starts.
    pub(crate) fn next_at(&self) -> usize { self.offset }

    /// Whether no token is left.
    pub(crate) fn is_empty(&self) -> bool { self.rest().is_empty() }

    /// Whether a `T` comes next, without reading it. Code that goes on to
    /// read the `T` calls `read` or `eat` instead, so it is lexed once.
    pub(crate) fn peek<T: Token<'s>>(&self) -> bool {
        let mut ahead = *self;
        ahead.eat::<T>()
    }

    /// Reads a `T` if one comes next.
    pub(crate) fn read<T: Token<'s>>(&mut self) -> Option<T> {
        let (token, length) = T::lex(self.rest(), self.offset)?;
        self.advance(length);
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

    /// Reads a `T`.
    pub(crate) fn parse<T: Parse<'s>>(
        &mut self,
    ) -> Result<T, SpannedError> {
        T::parse(self)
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
    fn rest(&self) -> &'s str { &self.source[self.offset..] }
}

/// One or more `T` with a `P` between them.
///
/// This struct does not allow a trailing `P` at the end of the sequence.
pub(crate) struct Punctuated<T, P> {
    /// The items, in order.
    items: Vec<T>,
    /// What separates them.
    separator: PhantomData<P>,
}

impl<T, P> Punctuated<T, P> {
    /// Reads one or more of what `item` reads.
    pub(crate) fn parse_with<'s>(
        input: &mut ParseStream<'s>,
        item: fn(&mut ParseStream<'s>) -> Result<T, SpannedError>,
    ) -> Result<Self, SpannedError>
    where
        P: Token<'s>,
    {
        let mut items = vec![item(input)?];
        while input.eat::<P>() {
            items.push(item(input)?);
        }
        Ok(Self {
            items,
            separator: PhantomData,
        })
    }

    /// How many items there are.
    pub(crate) fn len(&self) -> usize { self.items.len() }
}

impl<'s, T: Parse<'s>, P: Token<'s>> Parse<'s> for Punctuated<T, P> {
    fn parse(input: &mut ParseStream<'s>) -> Result<Self, SpannedError> {
        Self::parse_with(input, T::parse)
    }
}

impl<T, P> IntoIterator for Punctuated<T, P> {
    type IntoIter = std::vec::IntoIter<T>;
    type Item = T;

    fn into_iter(self) -> Self::IntoIter { self.items.into_iter() }
}

/// A type for what stands between a pair of delimiters.
macro_rules! delimited {
    ($($(#[$doc:meta])* $name:ident($open:ident, $close:ident);)*) => {$(
        $(#[$doc])*
        pub(crate) struct $name<T>(pub T);

        impl<T> $name<T> {
            /// Reads the delimiters around what `content` reads.
            pub(crate) fn parse_with<'s>(
                input: &mut ParseStream<'s>,
                content: impl FnOnce(
                    &mut ParseStream<'s>,
                ) -> Result<T, SpannedError>,
            ) -> Result<Self, SpannedError> {
                Self::parse_optional_with(input, content)?
                    .ok_or_else(|| input.error($open::MISSING))
            }

            /// Reads the delimiters around what `content` reads, or
            /// nothing if the opening one doesn't come next.
            pub(crate) fn parse_optional_with<'s>(
                input: &mut ParseStream<'s>,
                content: impl FnOnce(
                    &mut ParseStream<'s>,
                ) -> Result<T, SpannedError>,
            ) -> Result<Option<Self>, SpannedError> {
                if !input.eat::<$open>() {
                    return Ok(None);
                }
                let inner = content(input)?;
                input.parse::<$close>()?;
                Ok(Some(Self(inner)))
            }
        }

        impl<'s, T: Parse<'s>> Parse<'s> for $name<T> {
            fn parse(
                input: &mut ParseStream<'s>,
            ) -> Result<Self, SpannedError> {
                Self::parse_with(input, T::parse)
            }
        }

        impl<'s, T: Parse<'s>> Parse<'s> for Option<$name<T>> {
            fn parse(
                input: &mut ParseStream<'s>,
            ) -> Result<Self, SpannedError> {
                $name::parse_optional_with(input, T::parse)
            }
        }
    )*};
}

delimited! {
    /// `(` T `)`
    Parenthesized(OpenParen, CloseParen);
    /// `[` T `]`
    Bracketed(OpenBracket, CloseBracket);
    /// `{` T `}`
    Braced(OpenBrace, CloseBrace);
}
