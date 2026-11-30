//! The syntax tree, with one type for each grammar rule that carries
//! meaning. Names borrow the source, and spans are its byte ranges.

use std::range::Range;

/// A whole rules file.
#[derive(Debug)]
pub(crate) struct File<'s> {
    /// Every top-level item. File order is rule order.
    pub declarations: Vec<Declaration<'s>>,
}

/// One top-level item of a rules file.
#[derive(Debug)]
pub(crate) enum Declaration<'s> {
    /// `name on links { ... } => ...;`
    Rule(Rule<'s>),
    /// `concept name(parameter) { ... }`
    Concept(Concept<'s>),
    /// `name = ...;`
    Fragment(Fragment<'s>),
}

/// A `name on links { ... }` declaration, which builds relations.
#[derive(Debug)]
pub(crate) struct Rule<'s> {
    /// Unique among rules, and used in errors.
    pub name: Name<'s>,
    /// The labels a starting link may have.
    pub anchor: Links<'s>,
    /// The alternatives separated by a top-level `|`, in priority order.
    pub branches: Vec<Branch<'s>>,
}

/// One `path => relation` alternative of a rule.
#[derive(Debug)]
pub(crate) struct Branch<'s> {
    /// The walk that has to succeed.
    pub path: Path<'s>,
    /// What the walk builds when it does.
    pub relation: Relation<'s>,
}

/// A `concept name(parameter) { ... }` declaration, which says what words
/// make up a concept.
#[derive(Debug)]
pub(crate) struct Concept<'s> {
    /// The name a relation argument uses, such as `noun`.
    pub name: Name<'s>,
    /// The name of the word the caller passes, such as `head`.
    pub parameter: Name<'s>,
    /// The walk from `parameter` that saves `words` and `quantity`.
    pub path: Path<'s>,
}

/// A `name = steps;` declaration, a piece of a trip that others reuse.
#[derive(Debug)]
pub(crate) struct Fragment<'s> {
    /// The name that steps refer to, such as `aux`.
    pub name: Name<'s>,
    /// The steps that replace each use of the name.
    pub steps: Steps<'s>,
}

/// The whole walk of a branch or concept.
#[derive(Debug)]
pub(crate) struct Path<'s> {
    /// The comma separated trips, run in written order.
    pub trips: Vec<Trip<'s>>,
}

/// One part of a path, which states where it starts.
#[derive(Debug)]
pub(crate) enum Trip<'s> {
    /// A walk from an origin, such as `^.R:v->aux->S.L`.
    Walk {
        /// Where the walk starts.
        origin: Origin<'s>,
        /// The saves and repetitions on the origin, such as `:v`.
        postfixes: Vec<Postfix<'s>>,
        /// The items after the origin, joined by `->`.
        items: Vec<Item<'s>>,
    },
    /// A parenthesized path, such as `(@start->NN.L)?`.
    Group {
        /// The trips inside the parentheses.
        path: Path<'s>,
        /// The repetitions after them.
        quantifiers: Vec<Quantifier>,
    },
}

/// Where a trip starts.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Origin<'s> {
    /// An end of the starting link, `^.L` or `^.R`.
    Anchor {
        /// The end to start from.
        end: End,
        /// Where the `^` is, for errors about it.
        span: Range<usize>,
    },
    /// A saved word, `@name`.
    Saved(Name<'s>),
}

/// Which end of a link a walk lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// `.L`, the link's left word.
    Left,
    /// `.R`, the link's right word.
    Right,
}

/// The part of a walk that continues from the current word.
#[derive(Debug)]
pub(crate) struct Steps<'s> {
    /// The `|` separated sequences, such as `a->b | c`.
    pub alternatives: Vec<Sequence<'s>>,
}

/// Items that are walked one after the other.
#[derive(Debug)]
pub(crate) struct Sequence<'s> {
    /// The items joined by `->`.
    pub items: Vec<Item<'s>>,
}

/// One element between two arrows, such as `NN.L:quantity*`.
#[derive(Debug)]
pub(crate) struct Item<'s> {
    /// What is walked.
    pub atom: Atom<'s>,
    /// The repetitions and saves after it, applied left to right.
    pub postfixes: Vec<Postfix<'s>>,
}

/// The walked part of an item, before its postfixes.
#[derive(Debug)]
pub(crate) enum Atom<'s> {
    /// Follows one link, such as `J.R`.
    Step {
        /// The labels the link may have.
        links: Links<'s>,
        /// The end of the link to land on.
        end: End,
    },
    /// A use of a fragment, such as `aux`.
    Fragment(Name<'s>),
    /// Parenthesized steps, such as `(TO.R->I.R | Pg.R)`.
    Group(Steps<'s>),
}

/// What may follow an atom or an origin.
#[derive(Debug)]
pub(crate) enum Postfix<'s> {
    /// Repeats everything to its left.
    Repeat(Quantifier),
    /// `:name`, which saves the current word.
    Save(Name<'s>),
}

/// How many times something repeats, written `?`, `*`, `+` or `{n,m}`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Quantifier {
    /// The fewest repetitions that match.
    pub min: u32,
    /// The most repetitions, or `None` for no limit.
    pub max: Option<u32>,
}

/// One link or a `[A | B]` list, in an anchor or a step.
#[derive(Debug)]
pub(crate) struct Links<'s> {
    /// The links that may match, in priority order. Never empty.
    pub alternatives: Vec<Link<'s>>,
}

/// A link label as a rule writes it, such as `MVp` or `PP!`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Link<'s> {
    /// The uppercase relation, `MV` in `MVp`.
    pub code: &'s str,
    /// The rest, `p` in `MVp`. Empty or at most 9 bytes.
    pub subscript: &'s str,
    /// Whether `!` asks for exactly this subscript.
    pub exact: bool,
    /// Where the link is, for errors about it.
    pub span: Range<usize>,
}

/// The output after `=>`, such as `Agent(noun(s), verb(v))`.
#[derive(Debug)]
pub(crate) struct Relation<'s> {
    /// The relation's name, such as `Agent`.
    pub name: Name<'s>,
    /// The concepts it joins, in the relation's field order.
    pub arguments: Vec<Argument<'s>>,
}

/// One `concept(word)` inside a relation.
#[derive(Debug)]
pub(crate) struct Argument<'s> {
    /// The concept declaration to run, such as `noun`.
    pub concept: Name<'s>,
    /// The saved word it starts from.
    pub word: Name<'s>,
}

/// An identifier as written, kept with its place for error messages.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Name<'s> {
    /// The identifier itself, borrowed from the source.
    pub text: &'s str,
    /// Where it is, for errors about it.
    pub span: Range<usize>,
}
