//! A linkage's words and links, indexed so a step finds the links beside
//! a word.

use link_grammar::{
    Language, Link, LinkLabel, LinkRelation, Linkage, Word,
};

use crate::hir::LinkSide;

/// The linkage's words and links, each pointing at the other.
pub(super) struct LinkageGraph<'l, L: Language> {
    /// Each word and the links on each side of it, by [`WordIndex`].
    words: Vec<WordNode<'l, L>>,
    /// Each link's label and words, by [`LinkId`], in linkage order.
    pub(super) links: Vec<LinkNode<L::Relation>>,
}

impl<'l, L: Language> LinkageGraph<'l, L> {
    /// `linkage`'s words and links.
    pub(super) fn new(linkage: &'l Linkage<'l, L>) -> Self {
        let links: Vec<_> =
            linkage.links().map(|link| LinkNode::from(&link)).collect();
        let mut words: Vec<_> =
            linkage.words().map(WordNode::new).collect();
        // In linkage order, so each word's links stay in linkage order.
        for (id, link) in links.iter().enumerate() {
            // If the word is on the link left side, then it has a
            // connection to a word on it's right and viceversa
            words[link.left.0].right.push(LinkId(id));
            words[link.right.0].left.push(LinkId(id));
        }
        Self { words, links }
    }

    /// The word at `index`.
    pub(super) fn word(
        &self,
        WordIndex(index): WordIndex,
    ) -> &WordNode<'l, L> {
        &self.words[index]
    }

    /// The link at `id`.
    fn link(&self, LinkId(id): LinkId) -> &LinkNode<L::Relation> {
        &self.links[id]
    }

    /// The links on `side` of `word`, in linkage order.
    pub(super) fn links_beside(
        &self,
        word: WordIndex,
        side: LinkSide,
    ) -> impl DoubleEndedIterator<Item = &LinkNode<L::Relation>> {
        self.word(word).links(side).iter().map(|&id| self.link(id))
    }
}

/// A link's label and the words on each side of it, read once from the
/// linkage.
#[derive(Debug, Clone, Copy)]
pub(super) struct LinkNode<R: LinkRelation> {
    /// The link's label, such as `MVp`.
    pub(super) label: LinkLabel<R>,
    /// The word on the link's left.
    left: WordIndex,
    /// The word on the link's right.
    right: WordIndex,
}

impl<R: LinkRelation> LinkNode<R> {
    /// The word on `side`.
    pub(super) fn word(&self, side: LinkSide) -> WordIndex {
        match side {
            LinkSide::Left => self.left,
            LinkSide::Right => self.right,
        }
    }
}

/// The label and the two word positions.
impl<L: Language> From<&Link<'_, L>> for LinkNode<L::Relation> {
    fn from(link: &Link<'_, L>) -> Self {
        Self {
            label: link.label(),
            left: WordIndex(link.left),
            right: WordIndex(link.right),
        }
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LinkId(usize);

/// A word's position in the linkage, as a link names its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct WordIndex(usize);
