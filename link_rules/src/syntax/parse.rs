//! Builds the [`ast`] from the tokens. Each type reads itself in the order
//! of its grammar rule, and the next token picks every choice.

use super::ast;
use super::error::SyntaxErrorKind;
use super::lexer::{Token, TokenKind};
use super::tokens::Tokens;
use crate::error::CompileError;

/// The most positions a link subscript has, which `Subscript::new`
/// asserts.
const SUBSCRIPT_POSITIONS: usize = 9;

/// A piece of syntax that reads itself from the tokens.
pub(super) trait Parse<'s>: Sized {
    /// Reads one from the front of `tokens`.
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError>;
}

impl<'s> Parse<'s> for ast::File<'s> {
    // { declaration }
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let mut declarations = Vec::new();
        while tokens.peek().kind != TokenKind::End {
            declarations.push(tokens.parse()?);
        }
        Ok(Self { declarations })
    }
}

impl<'s> Parse<'s> for ast::Declaration<'s> {
    // concept | rule | fragment
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let first = tokens.peek();
        match first.kind {
            TokenKind::Concept => tokens.parse().map(Self::Concept),
            TokenKind::Name(_) => Self::named(tokens),
            _ => Err(tokens.expected("a declaration", first)),
        }
    }
}

impl<'s> ast::Declaration<'s> {
    /// A rule or a fragment, which the token after the name tells apart.
    fn named(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let name = tokens.parse()?;
        let next = tokens.advance();
        match next.kind {
            TokenKind::On => {
                ast::Rule::after_on(name, tokens).map(Self::Rule)
            }
            TokenKind::Equals => ast::Fragment::after_equals(name, tokens)
                .map(Self::Fragment),
            _ => Err(tokens.expected("`on` or `=`", next)),
        }
    }
}

impl<'s> ast::Rule<'s> {
    /// `links branch { "|" branch } ";"`
    fn after_on(
        name: ast::Name<'s>,
        tokens: &mut Tokens<'s>,
    ) -> Result<Self, CompileError> {
        let anchor = tokens.parse()?;
        let branches = tokens.separated(TokenKind::Pipe)?;
        tokens.expect(TokenKind::Semicolon)?;
        Ok(Self {
            name,
            anchor,
            branches,
        })
    }
}

impl<'s> ast::Fragment<'s> {
    /// `steps ";"`
    fn after_equals(
        name: ast::Name<'s>,
        tokens: &mut Tokens<'s>,
    ) -> Result<Self, CompileError> {
        let steps = tokens.parse()?;
        tokens.expect(TokenKind::Semicolon)?;
        Ok(Self { name, steps })
    }
}

impl<'s> Parse<'s> for ast::Concept<'s> {
    // "concept" name "(" name ")" block
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        // The caller has seen the keyword.
        tokens.advance();
        let name = tokens.parse()?;
        tokens.expect(TokenKind::OpenParen)?;
        let parameter = tokens.parse()?;
        tokens.expect(TokenKind::CloseParen)?;
        let path = ast::Path::in_braces(tokens)?;
        Ok(Self {
            name,
            parameter,
            path,
        })
    }
}

impl<'s> Parse<'s> for ast::Branch<'s> {
    // block "=>" relation
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let path = ast::Path::in_braces(tokens)?;
        tokens.expect(TokenKind::FatArrow)?;
        Ok(Self {
            path,
            relation: tokens.parse()?,
        })
    }
}

impl<'s> Parse<'s> for ast::Path<'s> {
    // trip { "," trip }
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        Ok(Self {
            trips: tokens.separated(TokenKind::Comma)?,
        })
    }
}

impl<'s> ast::Path<'s> {
    /// `block = "{" path "}"`, the walk of a branch or a concept.
    fn in_braces(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        tokens.expect(TokenKind::OpenBrace)?;
        let path = tokens.parse()?;
        tokens.expect(TokenKind::CloseBrace)?;
        Ok(path)
    }
}

impl<'s> Parse<'s> for ast::Trip<'s> {
    // walk | group
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let first = tokens.peek();
        match first.kind {
            TokenKind::Caret | TokenKind::At => Self::walk(tokens),
            TokenKind::OpenParen => Self::group(tokens),
            _ => Err(tokens.expected("`^`, `@` or `(`", first)),
        }
    }
}

impl<'s> ast::Trip<'s> {
    /// `origin { postfix } { "->" item }`
    fn walk(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let origin = tokens.parse()?;
        let postfixes = ast::Postfix::all(tokens)?;
        let mut items = Vec::new();
        while tokens.take_if(TokenKind::Arrow) {
            items.push(tokens.parse()?);
        }
        Ok(Self::Walk {
            origin,
            postfixes,
            items,
        })
    }

    /// `"(" path ")" { quantifier }`
    fn group(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        tokens.expect(TokenKind::OpenParen)?;
        let path = tokens.parse()?;
        tokens.expect(TokenKind::CloseParen)?;
        let mut quantifiers = Vec::new();
        while tokens.peek().kind.starts_quantifier() {
            quantifiers.push(tokens.parse()?);
        }
        Ok(Self::Group { path, quantifiers })
    }
}

impl<'s> Parse<'s> for ast::Origin<'s> {
    // "^" end | "@" name
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let first = tokens.advance();
        match first.kind {
            TokenKind::Caret => Ok(Self::Anchor {
                end: tokens.parse()?,
                span: first.span,
            }),
            TokenKind::At => tokens.parse().map(Self::Saved),
            _ => Err(tokens.expected("`^` or `@`", first)),
        }
    }
}

impl<'s> Parse<'s> for ast::End {
    // ".L" | ".R"
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let next = tokens.advance();
        match next.kind {
            TokenKind::Left => Ok(Self::Left),
            TokenKind::Right => Ok(Self::Right),
            _ => Err(tokens.expected("`.L` or `.R`", next)),
        }
    }
}

impl<'s> Parse<'s> for ast::Steps<'s> {
    // sequence { "|" sequence }
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        Ok(Self {
            alternatives: tokens.separated(TokenKind::Pipe)?,
        })
    }
}

impl<'s> Parse<'s> for ast::Sequence<'s> {
    // item { "->" item }
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        Ok(Self {
            items: tokens.separated(TokenKind::Arrow)?,
        })
    }
}

impl<'s> Parse<'s> for ast::Item<'s> {
    // atom { postfix }
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        Ok(Self {
            atom: tokens.parse()?,
            postfixes: ast::Postfix::all(tokens)?,
        })
    }
}

impl<'s> Parse<'s> for ast::Atom<'s> {
    // links end | name | "(" steps ")"
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let first = tokens.peek();
        match first.kind {
            TokenKind::OpenBracket | TokenKind::Upper(_) => {
                Self::step(tokens)
            }
            TokenKind::Name(_) => tokens.parse().map(Self::Fragment),
            TokenKind::OpenParen => Self::group(tokens),
            _ => Err(tokens.expected("a step", first)),
        }
    }
}

impl<'s> ast::Atom<'s> {
    /// `links end`
    fn step(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        Ok(Self::Step {
            links: tokens.parse()?,
            end: tokens.parse()?,
        })
    }

    /// `"(" steps ")"`
    fn group(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        tokens.expect(TokenKind::OpenParen)?;
        let steps = tokens.parse()?;
        tokens.expect(TokenKind::CloseParen)?;
        Ok(Self::Group(steps))
    }
}

impl<'s> ast::Postfix<'s> {
    /// `{ postfix }`, every one that comes next.
    fn all(tokens: &mut Tokens<'s>) -> Result<Vec<Self>, CompileError> {
        let mut postfixes = Vec::new();
        while tokens.peek().kind.starts_postfix() {
            postfixes.push(tokens.parse()?);
        }
        Ok(postfixes)
    }
}

impl<'s> Parse<'s> for ast::Postfix<'s> {
    // quantifier | ":" name
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        if tokens.take_if(TokenKind::Colon) {
            tokens.parse().map(Self::Save)
        } else {
            tokens.parse().map(Self::Repeat)
        }
    }
}

impl<'s> Parse<'s> for ast::Quantifier {
    // "?" | "*" | "+" | range
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let first = tokens.advance();
        match first.kind {
            TokenKind::Question => Ok(Self {
                min: 0,
                max: Some(1),
            }),
            TokenKind::Star => Ok(Self { min: 0, max: None }),
            TokenKind::Plus => Ok(Self { min: 1, max: None }),
            TokenKind::OpenBrace => Self::after_brace(first, tokens),
            _ => Err(tokens.expected("a quantifier", first)),
        }
    }
}

impl ast::Quantifier {
    /// The rest of a range that `brace` opens.
    ///
    /// `{2} -> 2 to 2`, `{2,} -> 2 or more`, `{1,3} -> 1 to 3`
    fn after_brace<'s>(
        brace: Token<'s>,
        tokens: &mut Tokens<'s>,
    ) -> Result<Self, CompileError> {
        let min = tokens.parse()?;
        let max = if !tokens.take_if(TokenKind::Comma) {
            Some(min)
        } else if let TokenKind::Number(_) = tokens.peek().kind {
            Some(tokens.parse()?)
        } else {
            None
        };
        tokens.expect(TokenKind::CloseBrace)?;
        if max.is_some_and(|max| max < min) {
            return Err(
                tokens.error(brace, SyntaxErrorKind::EmptyRepetition)
            );
        }
        Ok(Self { min, max })
    }
}

/// A `number` of the grammar.
impl<'s> Parse<'s> for u32 {
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let next = tokens.advance();
        let TokenKind::Number(digits) = next.kind else {
            return Err(tokens.expected("a number", next));
        };
        digits.parse().map_err(|_| {
            tokens.error(next, SyntaxErrorKind::NumberTooLarge)
        })
    }
}

impl<'s> Parse<'s> for ast::Links<'s> {
    // link | "[" link { "," link } "]"
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        if !tokens.take_if(TokenKind::OpenBracket) {
            return Ok(Self {
                alternatives: vec![tokens.parse()?],
            });
        }
        let alternatives = tokens.separated(TokenKind::Comma)?;
        tokens.expect(TokenKind::CloseBracket)?;
        Ok(Self { alternatives })
    }
}

impl<'s> Parse<'s> for ast::Link<'s> {
    // "MVp!" -> code "MV", subscript "p", exact
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let next = tokens.advance();
        let TokenKind::Upper(word) = next.kind else {
            return Err(tokens.expected("a link", next));
        };
        let label = word.strip_suffix('!');
        let exact = label.is_some();
        let label = label.unwrap_or(word);
        let code_end = label
            .find(|c: char| !c.is_ascii_uppercase())
            .unwrap_or(label.len());
        let (code, subscript) = label.split_at(code_end);
        if subscript.contains(|c: char| c.is_ascii_uppercase()) {
            return Err(tokens.expected("a link", next));
        }
        if subscript.len() > SUBSCRIPT_POSITIONS {
            return Err(
                tokens.error(next, SyntaxErrorKind::SubscriptTooLong)
            );
        }
        Ok(Self {
            code,
            subscript,
            exact,
            span: next.span,
        })
    }
}

impl<'s> Parse<'s> for ast::Relation<'s> {
    // relation_name "(" argument { "," argument } ")"
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let name = ast::Name::of_relation(tokens)?;
        tokens.expect(TokenKind::OpenParen)?;
        let arguments = tokens.separated(TokenKind::Comma)?;
        tokens.expect(TokenKind::CloseParen)?;
        Ok(Self { name, arguments })
    }
}

impl<'s> Parse<'s> for ast::Argument<'s> {
    // name "(" name ")"
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let concept = tokens.parse()?;
        tokens.expect(TokenKind::OpenParen)?;
        let word = tokens.parse()?;
        tokens.expect(TokenKind::CloseParen)?;
        Ok(Self { concept, word })
    }
}

impl<'s> Parse<'s> for ast::Name<'s> {
    // name
    fn parse(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let next = tokens.advance();
        let TokenKind::Name(text) = next.kind else {
            return Err(tokens.expected("a name", next));
        };
        Ok(Self {
            text,
            span: next.span,
        })
    }
}

impl<'s> ast::Name<'s> {
    /// `relation_name`, an uppercase word of letters only.
    fn of_relation(tokens: &mut Tokens<'s>) -> Result<Self, CompileError> {
        let next = tokens.advance();
        match next.kind {
            TokenKind::Upper(text)
                if text.bytes().all(|b| b.is_ascii_alphabetic()) =>
            {
                Ok(Self {
                    text,
                    span: next.span,
                })
            }
            _ => Err(tokens.expected("a relation name", next)),
        }
    }
}

impl TokenKind<'_> {
    /// Whether a `quantifier` starts here.
    fn starts_quantifier(self) -> bool {
        matches!(
            self,
            Self::Question | Self::Star | Self::Plus | Self::OpenBrace
        )
    }

    /// Whether a `postfix` starts here.
    fn starts_postfix(self) -> bool {
        self == Self::Colon || self.starts_quantifier()
    }
}
