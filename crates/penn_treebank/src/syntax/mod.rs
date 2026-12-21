//! How a [`Tree`](crate::Tree) reads itself from the one-line string of
//! stanza or link grammar, after `syn::parse`.

mod stream;
mod token;
mod tree;

pub(crate) use stream::{Rooted, parse_str};
