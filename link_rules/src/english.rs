//! English, whose rules live in `rules/english.rules`.

use std::sync::LazyLock;

use link_grammar::english::{English, Relation};

use crate::{LanguageRules, Program};

/// The English rules, compiled the first time a graph needs them.
static PROGRAM: LazyLock<Program<Relation>> = LazyLock::new(|| {
    Program::compile(include_str!("../rules/english.rules"))
        .unwrap_or_else(|error| panic!("english.rules:{error}"))
});

impl LanguageRules for English {
    fn program() -> &'static Program<Relation> { &PROGRAM }
}
