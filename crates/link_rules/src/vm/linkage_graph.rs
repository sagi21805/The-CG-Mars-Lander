//! A linkage's words and links, indexed so a step finds the links beside
//! a word. A word such as `and` stands for other words, and those get its
//! links in its place, so the rules read "dogs and cats eat" as `dogs`
//! and `cats` each linked to `eat`.

use link_grammar::{
    Language, Link, LinkRelation, LinkSide, Linkage, Word,
};

use crate::LanguageRules;
use crate::valid_range::valid_range;

/// The linkage's words and links, each pointing at the other.
pub(super) struct LinkageGraph<'l, L: Language> {
    /// Each word and the links on each side of it, by [`WordIndex`].
    words: Vec<WordNode<'l, L>>,
    /// Each link, by [`LinkId`], in linkage order.
    links: Vec<MeantLink<L::Relation>>,
}

/// A link between two words that stand for themselves.
struct MeantLink<R: LinkRelation> {
    /// The link.
    link: Link<R>,
    /// The position in the linkage of the link it was made from. A link
    /// to a list gives one to each member, all with the same position.
    original: usize,
}

impl<'l, L: LanguageRules> LinkageGraph<'l, L> {
    /// `linkage`'s words and links, with each link to a word that stands
    /// for others replaced by a link to each of those.
    pub(super) fn new(linkage: &'l Linkage<'l, L>) -> Self {
        let mut graph = Self {
            words: linkage.words().map(WordNode::new).collect(),
            links: Vec::new(),
        };
        let stand_ins: Vec<_> = linkage
            .links()
            .filter_map(|link| graph.stand_in(link))
            .collect();
        for (original, link) in linkage.links().enumerate() {
            if graph.stand_in(link).is_some() {
                continue;
            }
            let rights = graph.meant(&stand_ins, link.right);
            for left in graph.meant(&stand_ins, link.left) {
                for &right in &rights {
                    let link = Link {
                        left,
                        right,
                        ..link
                    };
                    graph.add(MeantLink { link, original });
                }
            }
        }
        graph
    }

    /// The word that stands for the word at `link`'s other end, if one
    /// does.
    fn stand_in(&self, link: Link<L::Relation>) -> Option<StandIn> {
        let end = |word: usize| {
            L::meant_end(link.label, self.words[word].word.text())
        };
        if end(link.right) == Some(LinkSide::Left) {
            return Some(StandIn {
                word: link.right,
                meant: link.left,
            });
        }
        (end(link.left) == Some(LinkSide::Right)).then_some(StandIn {
            word: link.left,
            meant: link.right,
        })
    }

    /// The words that the word at `index` means, in sentence order.
    ///
    /// `cats` -> `cats`
    /// `and` in "dogs, cats and foxes" -> `dogs`, `cats`, `foxes`
    /// `or` in "fish or bread" -> none
    fn meant(&self, stand_ins: &[StandIn], index: usize) -> Vec<usize> {
        let mut inner = stand_ins
            .iter()
            .filter(|stand_in| stand_in.word == index)
            .peekable();
        if inner.peek().is_none() {
            return vec![index];
        }
        if !L::means_each(self.words[index].word.text()) {
            return Vec::new();
        }
        // A comma in a list is itself a member of the `and`.
        let mut words: Vec<_> = inner
            .flat_map(|stand_in| self.meant(stand_ins, stand_in.meant))
            .collect();
        words.sort_unstable();
        words
    }

    /// Adds `meant`, unless replacing a word turned it around. Every link
    /// has its left word first, so a walk that keeps to one side ends.
    fn add(&mut self, meant: MeantLink<L::Relation>) {
        let Link { left, right, .. } = meant.link;
        if left >= right {
            return;
        }
        let id = LinkId(self.links.len());
        self.words[left].right.push(id);
        self.words[right].left.push(id);
        self.links.push(meant);
    }
}

/// A word that stands for another, such as `and` for a member of its
/// list, by their positions in the linkage.
struct StandIn {
    /// The word that stands for the other.
    word: usize,
    /// The word it means.
    meant: usize,
}

impl<'l, L: Language> LinkageGraph<'l, L> {
    /// The word at `index`.
    pub(super) fn word(&self, index: WordIndex) -> &WordNode<'l, L> {
        &self.words[index.index()]
    }

    /// The link at `id`.
    fn link(&self, LinkId(id): LinkId) -> &Link<L::Relation> {
        &self.links[id].link
    }

    /// Whether `a` and `b` were made from one link of the linkage, so they
    /// link a word to two members of a list.
    pub(super) fn is_one_link(
        &self,
        LinkId(a): LinkId,
        LinkId(b): LinkId,
    ) -> bool {
        self.links[a].original == self.links[b].original
    }

    /// Each link and its id, in linkage order.
    pub(super) fn links(
        &self,
    ) -> impl Iterator<Item = (LinkId, &Link<L::Relation>)> {
        self.links
            .iter()
            .enumerate()
            .map(|(id, meant)| (LinkId(id), &meant.link))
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
