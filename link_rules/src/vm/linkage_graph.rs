//! A linkage's words and links, indexed so a step finds the links beside
//! a word.

use link_grammar::{Language, Link, LinkSide, Linkage, Word};

use crate::valid_range::valid_range;

/// The linkage's words and links, each pointing at the other.
pub(super) struct LinkageGraph<'l, L: Language> {
    /// Each word and the links on each side of it, by [`WordIndex`].
    words: Vec<WordNode<'l, L>>,
    /// Each link, by [`LinkId`], in linkage order.
    links: Vec<Link<L::Relation>>,
}

impl<'l, L: Language> LinkageGraph<'l, L> {
    /// `linkage`'s words and links.
    pub(super) fn new(linkage: &'l Linkage<'l, L>) -> Self {
        let links: Vec<_> = linkage.links().collect();
        let mut words: Vec<_> =
            linkage.words().map(WordNode::new).collect();
        // In linkage order, so each word's links stay in linkage order.
        for (id, link) in links.iter().enumerate() {
            // If the word is on the link left side, then it has a
            // connection to a word on it's right and viceversa
            words[link.left].right.push(LinkId(id));
            words[link.right].left.push(LinkId(id));
        }
        Self { words, links }
    }

    /// The word at `index`.
    pub(super) fn word(&self, index: WordIndex) -> &WordNode<'l, L> {
        &self.words[index.index()]
    }

    /// The link at `id`.
    fn link(&self, LinkId(id): LinkId) -> &Link<L::Relation> {
        &self.links[id]
    }

    /// Each link and its id, in linkage order.
    pub(super) fn links(
        &self,
    ) -> impl Iterator<Item = (LinkId, &Link<L::Relation>)> {
        self.links
            .iter()
            .enumerate()
            .map(|(id, link)| (LinkId(id), link))
    }

    /// The links on `side` of `word` and their ids, in linkage order.
    pub(super) fn links_beside(
        &self,
        word: WordIndex,
        side: LinkSide,
    ) -> impl Iterator<Item = (LinkId, &Link<L::Relation>)> {
        self.word(word)
            .links(side)
            .iter()
            .map(|&id| (id, self.link(id)))
    }
}

/// A word and the links on each side of it.
pub(super) struct WordNode<'l, L: Language> {
    /// The word itself.
    pub(super) word: Word<'l, L>,
    /// The links to the word's left, in linkage order.
    left: Vec<LinkId>,
    /// The links to the word's right, in linkage order.
    right: Vec<LinkId>,
}

impl<'l, L: Language> WordNode<'l, L> {
    /// `word`, with no links yet.
    fn new(word: Word<'l, L>) -> Self {
        Self {
            word,
            left: Vec::new(),
            right: Vec::new(),
        }
    }

    /// The links on `side` of the word, in linkage order.
    fn links(&self, side: LinkSide) -> &[LinkId] {
        match side {
            LinkSide::Left => &self.left,
            LinkSide::Right => &self.right,
        }
    }
}

/// A link's position in the linkage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LinkId(usize);

valid_range! {
    /// A word's position in the linkage, as a link names its ends.
    pub(super) struct WordIndex(u16 is 0..=0x7FFF);
}

impl WordIndex {
    /// The word at `position`, which a link of the linkage names.
    pub(super) fn new(position: usize) -> Self {
        u16::try_from(position)
            .ok()
            .and_then(Self::checked)
            .expect("a linkage has fewer than 32768 words")
    }

    /// The position in the linkage's words.
    pub(super) fn index(self) -> usize { usize::from(self.get()) }
}
