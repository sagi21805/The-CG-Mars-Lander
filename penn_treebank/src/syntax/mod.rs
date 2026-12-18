//! How a [`Tree`](crate::Tree) reads itself from stanza's one-line
//! string, after `syn::parse`.

mod stream;
mod token;
mod tree;

pub(crate) use stream::{Parenthesized, ParseStream};
