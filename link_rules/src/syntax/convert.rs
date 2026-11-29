//! Turns the untyped tree of `pest` into the [`ast`]. Each type builds
//! itself from the node of its grammar rule, and a node that the grammar
//! rules out is a bug.

use std::range::Range;

use extend::ext;
use pest::iterators::{Pair, Pairs};

use super::ast;
use super::error::{SyntaxError, SyntaxErrorKind};
use super::grammar::Rule;

/// The most positions a link subscript has, which `Subscript::new`
/// asserts.
const SUBSCRIPT_POSITIONS: usize = 9;

#[ext(name = GrammarPairs)]
pub(super) impl<'s> Pairs<'s, Rule> {
    /// The next node, which the grammar requires to be there.
    fn child(&mut self) -> Pair<'s, Rule> {
        self.next().expect("the grammar requires this node")
    }

    /// Every remaining node, converted in order.
    fn converted<T>(self) -> Result<Vec<T>, SyntaxError>
    where
        T: TryFrom<Pair<'s, Rule>, Error = SyntaxError>,
    {
        self.map(T::try_from).collect()
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::File<'s> {
    type Error = SyntaxError;

    // declaration*, EOI
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let declarations = pair
            .into_inner()
            .filter(|child| child.as_rule() != Rule::EOI)
            .map(ast::Declaration::try_from)
            .collect::<Result<_, _>>()?;
        Ok(Self { declarations })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Declaration<'s> {
    type Error = SyntaxError;

    // rule | concept | fragment
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        match pair.as_rule() {
            Rule::rule => pair.try_into().map(Self::Rule),
            Rule::concept => pair.try_into().map(Self::Concept),
            Rule::fragment => pair.try_into().map(Self::Fragment),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Rule<'s> {
    type Error = SyntaxError;

    // name, on_keyword, links, branch+
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        let name = children.child().into();
        // The `on` keyword leaves a node of its own.
        children.child();
        Ok(Self {
            name,
            anchor: children.child().try_into()?,
            branches: children.converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Branch<'s> {
    type Error = SyntaxError;

    // path, relation
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        Ok(Self {
            path: children.child().try_into()?,
            relation: children.child().into(),
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Concept<'s> {
    type Error = SyntaxError;

    // concept_keyword, name, path
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        children.child();
        Ok(Self {
            name: children.child().into(),
            path: children.child().try_into()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Fragment<'s> {
    type Error = SyntaxError;

    // name, steps
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        Ok(Self {
            name: children.child().into(),
            steps: children.child().try_into()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Path<'s> {
    type Error = SyntaxError;

    // (walk | group_trip)+
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        Ok(Self {
            trips: pair.into_inner().converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Trip<'s> {
    type Error = SyntaxError;

    // walk | group_trip
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        match pair.as_rule() {
            Rule::walk => Self::walk(pair),
            Rule::group_trip => Self::group(pair),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl<'s> ast::Trip<'s> {
    /// `(anchor | saved), (save | quantifier)*, item*`
    fn walk(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        let origin = children.child().into();
        let (items, postfixes): (Vec<_>, Vec<_>) =
            children.partition(|child| child.as_rule() == Rule::item);
        Ok(Self::Walk {
            origin,
            postfixes: postfixes
                .into_iter()
                .map(ast::Postfix::try_from)
                .collect::<Result<_, _>>()?,
            items: items
                .into_iter()
                .map(ast::Item::try_from)
                .collect::<Result<_, _>>()?,
        })
    }

    /// `path, quantifier*`
    fn group(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        Ok(Self::Group {
            path: children.child().try_into()?,
            quantifiers: children.converted()?,
        })
    }
}

impl<'s> From<Pair<'s, Rule>> for ast::Origin<'s> {
    // anchor | saved
    fn from(pair: Pair<'s, Rule>) -> Self {
        let kind = pair.as_rule();
        let child = pair.into_inner().child();
        match kind {
            Rule::anchor => Self::Anchor(child.into()),
            Rule::saved => Self::Saved(child.into()),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl From<Pair<'_, Rule>> for ast::End {
    // left | right
    fn from(pair: Pair<'_, Rule>) -> Self {
        match pair.as_rule() {
            Rule::left => Self::Left,
            Rule::right => Self::Right,
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Steps<'s> {
    type Error = SyntaxError;

    // sequence+
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        Ok(Self {
            alternatives: pair.into_inner().converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Sequence<'s> {
    type Error = SyntaxError;

    // item+
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        Ok(Self {
            items: pair.into_inner().converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Item<'s> {
    type Error = SyntaxError;

    // (step | fragment_use | group), (save | quantifier)*
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let mut children = pair.into_inner();
        Ok(Self {
            atom: children.child().try_into()?,
            postfixes: children.converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Atom<'s> {
    type Error = SyntaxError;

    // step | fragment_use | group
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let kind = pair.as_rule();
        let mut children = pair.into_inner();
        match kind {
            Rule::step => Ok(Self::Step {
                links: children.child().try_into()?,
                end: children.child().into(),
            }),
            Rule::fragment_use => {
                Ok(Self::Fragment(children.child().into()))
            }
            Rule::group => children.child().try_into().map(Self::Group),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Postfix<'s> {
    type Error = SyntaxError;

    // save | quantifier
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        match pair.as_rule() {
            Rule::save => Ok(Self::Save(pair.into_inner().child().into())),
            Rule::quantifier => pair.try_into().map(Self::Repeat),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl TryFrom<Pair<'_, Rule>> for ast::Quantifier {
    type Error = SyntaxError;

    // optional | star | plus | range
    fn try_from(pair: Pair<'_, Rule>) -> Result<Self, SyntaxError> {
        let kind = pair.into_inner().child();
        match kind.as_rule() {
            Rule::optional => Ok(Self {
                min: 0,
                max: Some(1),
            }),
            Rule::star => Ok(Self { min: 0, max: None }),
            Rule::plus => Ok(Self { min: 1, max: None }),
            Rule::range => Self::from_range(kind),
            other => unreachable!("the grammar allows no {other:?} here"),
        }
    }
}

impl ast::Quantifier {
    /// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
    fn from_range(range: Pair<'_, Rule>) -> Result<Self, SyntaxError> {
        let position = range.line_col().into();
        let mut children = range.into_inner();
        let min = children.child().number()?;
        let max = match children.next() {
            Some(bound) => bound
                .into_inner()
                .next()
                .map(|number| number.number())
                .transpose()?,
            None => Some(min),
        };
        if max.is_some_and(|max| max < min) {
            return Err(SyntaxError::new(
                position,
                SyntaxErrorKind::EmptyRepetition,
            ));
        }
        Ok(Self { min, max })
    }
}

#[ext]
impl Pair<'_, Rule> {
    /// The value of a `number` node.
    fn number(&self) -> Result<u32, SyntaxError> {
        self.as_str().parse().map_err(|_| {
            SyntaxError::new(
                self.line_col().into(),
                SyntaxErrorKind::NumberTooLarge,
            )
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Links<'s> {
    type Error = SyntaxError;

    // link+
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        Ok(Self {
            alternatives: pair.into_inner().converted()?,
        })
    }
}

impl<'s> TryFrom<Pair<'s, Rule>> for ast::Link<'s> {
    type Error = SyntaxError;

    // code, subscript, exact?
    fn try_from(pair: Pair<'s, Rule>) -> Result<Self, SyntaxError> {
        let position = pair.line_col().into();
        let span = pair.as_span();
        let mut children = pair.into_inner();
        let code = children.child().as_str();
        let subscript = children.child().as_str();
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(SyntaxError::new(
                position,
                SyntaxErrorKind::SubscriptTooLong,
            ));
        }
        Ok(Self {
            code,
            subscript,
            exact: children.next().is_some(),
            span: Range {
                start: span.start(),
                end: span.end(),
            },
        })
    }
}

impl<'s> From<Pair<'s, Rule>> for ast::Relation<'s> {
    // relation_name, argument+
    fn from(pair: Pair<'s, Rule>) -> Self {
        let mut children = pair.into_inner();
        Self {
            name: children.child().into(),
            arguments: children.map(ast::Argument::from).collect(),
        }
    }
}

impl<'s> From<Pair<'s, Rule>> for ast::Argument<'s> {
    // name, name
    fn from(pair: Pair<'s, Rule>) -> Self {
        let mut children = pair.into_inner();
        Self {
            concept: children.child().into(),
            word: children.child().into(),
        }
    }
}

impl<'s> From<Pair<'s, Rule>> for ast::Name<'s> {
    // name | relation_name
    fn from(pair: Pair<'s, Rule>) -> Self {
        let span = pair.as_span();
        Self {
            text: pair.as_str(),
            span: Range {
                start: span.start(),
                end: span.end(),
            },
        }
    }
}
