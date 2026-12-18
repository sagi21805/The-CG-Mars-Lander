//! The tags of the Penn Treebank (Marcus et al. 1993, Tables 2 and 3),
//! and the later ones that stanza's English model prints.

/// The part of speech of a word (Table 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PosTag {
    /// `CC`
    CoordinatingConjunction,
    /// `CD`
    CardinalNumber,
    /// `DT`
    Determiner,
    /// `EX`
    ExistentialThere,
    /// `FW`
    ForeignWord,
    /// `IN`
    PrepositionOrSubordinatingConjunction,
    /// `JJ`
    Adjective,
    /// `JJR`
    ComparativeAdjective,
    /// `JJS`
    SuperlativeAdjective,
    /// `LS`
    ListItemMarker,
    /// `MD`
    Modal,
    /// `NN`
    SingularOrMassNoun,
    /// `NNS`
    PluralNoun,
    /// `NNP`
    SingularProperNoun,
    /// `NNPS`
    PluralProperNoun,
    /// `PDT`
    Predeterminer,
    /// `POS`
    PossessiveEnding,
    /// `PRP`
    PersonalPronoun,
    /// `PRP$`, which the paper writes `PP$`
    PossessivePronoun,
    /// `RB`
    Adverb,
    /// `RBR`
    ComparativeAdverb,
    /// `RBS`
    SuperlativeAdverb,
    /// `RP`
    Particle,
    /// `SYM`
    Symbol,
    /// `TO`
    To,
    /// `UH`
    Interjection,
    /// `VB`
    BaseFormVerb,
    /// `VBD`
    PastTenseVerb,
    /// `VBG`
    GerundOrPresentParticiple,
    /// `VBN`
    PastParticiple,
    /// `VBP`
    NonThirdPersonSingularPresentVerb,
    /// `VBZ`
    ThirdPersonSingularPresentVerb,
    /// `WDT`
    WhDeterminer,
    /// `WP`
    WhPronoun,
    /// `WP$`
    PossessiveWhPronoun,
    /// `WRB`
    WhAdverb,
    /// `#`
    PoundSign,
    /// `$`
    DollarSign,
    /// `.`
    SentenceFinalPunctuation,
    /// `,`
    Comma,
    /// `:`
    Colon,
    /// `-LRB-`, which stanza prints for `(`
    LeftBracket,
    /// `-RRB-`, which stanza prints for `)`
    RightBracket,
    /// `"`
    StraightDoubleQuote,
    /// `` ` ``
    LeftOpenSingleQuote,
    /// ``` `` ```
    LeftOpenDoubleQuote,
    /// `'`
    RightCloseSingleQuote,
    /// `''`
    RightCloseDoubleQuote,
    // Not in the paper. Stanza's English model is trained on later Penn
    // data, which has them.
    /// `HYPH`
    Hyphen,
    /// `NFP`
    NonFinalPunctuation,
    /// `ADD`, such as an e-mail address or a URL
    Address,
    /// `AFX`
    Affix,
    /// `XX`
    Unknown,
    /// `GW`, a piece of a word split by a typo
    GoesWith,
}

/// The category of a phrase (Table 3). No phrase tag is also a
/// [`PosTag`], so the tag alone says whether a node is a phrase or a
/// word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhraseTag {
    /// `ADJP`
    AdjectivePhrase,
    /// `ADVP`
    AdverbPhrase,
    /// `NP`
    NounPhrase,
    /// `PP`
    PrepositionalPhrase,
    /// `S`
    DeclarativeClause,
    /// `SBAR`
    SubordinateClause,
    /// `SBARQ`
    DirectQuestion,
    /// `SINV`
    InvertedDeclarativeSentence,
    /// `SQ`
    InvertedQuestion,
    /// `VP`
    VerbPhrase,
    /// `WHADVP`
    WhAdverbPhrase,
    /// `WHNP`
    WhNounPhrase,
    /// `WHPP`
    WhPrepositionalPhrase,
    /// `X`
    Uncertain,
    // Not in the paper. Stanza puts `ROOT` around every tree, and the
    // rest are the later Penn labels.
    /// `ROOT`
    Root,
    /// `CONJP`
    ConjunctionPhrase,
    /// `FRAG`
    Fragment,
    /// `INTJ`
    Interjection,
    /// `LST`
    ListMarker,
    /// `NAC`
    NotAConstituent,
    /// `NX`
    NounPhraseHead,
    /// `PRN`
    Parenthetical,
    /// `PRT`
    Particle,
    /// `QP`
    QuantifierPhrase,
    /// `RRC`
    ReducedRelativeClause,
    /// `UCP`
    UnlikeCoordinatedPhrase,
    /// `WHADJP`
    WhAdjectivePhrase,
}

/// A part of speech by its text. The error gives the text back.
impl<'a> TryFrom<&'a str> for PosTag {
    type Error = &'a str;

    fn try_from(tag: &'a str) -> Result<Self, &'a str> {
        match tag {
            "CC" => Ok(Self::CoordinatingConjunction),
            "CD" => Ok(Self::CardinalNumber),
            "DT" => Ok(Self::Determiner),
            "EX" => Ok(Self::ExistentialThere),
            "FW" => Ok(Self::ForeignWord),
            "IN" => Ok(Self::PrepositionOrSubordinatingConjunction),
            "JJ" => Ok(Self::Adjective),
            "JJR" => Ok(Self::ComparativeAdjective),
            "JJS" => Ok(Self::SuperlativeAdjective),
            "LS" => Ok(Self::ListItemMarker),
            "MD" => Ok(Self::Modal),
            "NN" => Ok(Self::SingularOrMassNoun),
            "NNS" => Ok(Self::PluralNoun),
            "NNP" => Ok(Self::SingularProperNoun),
            "NNPS" => Ok(Self::PluralProperNoun),
            "PDT" => Ok(Self::Predeterminer),
            "POS" => Ok(Self::PossessiveEnding),
            "PRP" => Ok(Self::PersonalPronoun),
            // Footnote 7 renamed `PP` to `PRP`, and the samples kept
            // `PP$`.
            "PRP$" | "PP$" => Ok(Self::PossessivePronoun),
            "RB" => Ok(Self::Adverb),
            "RBR" => Ok(Self::ComparativeAdverb),
            "RBS" => Ok(Self::SuperlativeAdverb),
            "RP" => Ok(Self::Particle),
            "SYM" => Ok(Self::Symbol),
            "TO" => Ok(Self::To),
            "UH" => Ok(Self::Interjection),
            "VB" => Ok(Self::BaseFormVerb),
            "VBD" => Ok(Self::PastTenseVerb),
            "VBG" => Ok(Self::GerundOrPresentParticiple),
            "VBN" => Ok(Self::PastParticiple),
            "VBP" => Ok(Self::NonThirdPersonSingularPresentVerb),
            "VBZ" => Ok(Self::ThirdPersonSingularPresentVerb),
            "WDT" => Ok(Self::WhDeterminer),
            "WP" => Ok(Self::WhPronoun),
            "WP$" => Ok(Self::PossessiveWhPronoun),
            "WRB" => Ok(Self::WhAdverb),
            "#" => Ok(Self::PoundSign),
            "$" => Ok(Self::DollarSign),
            "." => Ok(Self::SentenceFinalPunctuation),
            "," => Ok(Self::Comma),
            ":" => Ok(Self::Colon),
            "-LRB-" => Ok(Self::LeftBracket),
            "-RRB-" => Ok(Self::RightBracket),
            "\"" => Ok(Self::StraightDoubleQuote),
            "`" => Ok(Self::LeftOpenSingleQuote),
            "``" => Ok(Self::LeftOpenDoubleQuote),
            "'" => Ok(Self::RightCloseSingleQuote),
            "''" => Ok(Self::RightCloseDoubleQuote),
            "HYPH" => Ok(Self::Hyphen),
            "NFP" => Ok(Self::NonFinalPunctuation),
            "ADD" => Ok(Self::Address),
            "AFX" => Ok(Self::Affix),
            "XX" => Ok(Self::Unknown),
            "GW" => Ok(Self::GoesWith),
            _ => Err(tag),
        }
    }
}

/// A phrase category by its text. The error gives the text back.
impl<'a> TryFrom<&'a str> for PhraseTag {
    type Error = &'a str;

    fn try_from(tag: &'a str) -> Result<Self, &'a str> {
        match tag {
            "ADJP" => Ok(Self::AdjectivePhrase),
            "ADVP" => Ok(Self::AdverbPhrase),
            "NP" => Ok(Self::NounPhrase),
            "PP" => Ok(Self::PrepositionalPhrase),
            "S" => Ok(Self::DeclarativeClause),
            "SBAR" => Ok(Self::SubordinateClause),
            "SBARQ" => Ok(Self::DirectQuestion),
            "SINV" => Ok(Self::InvertedDeclarativeSentence),
            "SQ" => Ok(Self::InvertedQuestion),
            "VP" => Ok(Self::VerbPhrase),
            "WHADVP" => Ok(Self::WhAdverbPhrase),
            "WHNP" => Ok(Self::WhNounPhrase),
            "WHPP" => Ok(Self::WhPrepositionalPhrase),
            "X" => Ok(Self::Uncertain),
            "ROOT" => Ok(Self::Root),
            "CONJP" => Ok(Self::ConjunctionPhrase),
            "FRAG" => Ok(Self::Fragment),
            "INTJ" => Ok(Self::Interjection),
            "LST" => Ok(Self::ListMarker),
            "NAC" => Ok(Self::NotAConstituent),
            "NX" => Ok(Self::NounPhraseHead),
            "PRN" => Ok(Self::Parenthetical),
            "PRT" => Ok(Self::Particle),
            "QP" => Ok(Self::QuantifierPhrase),
            "RRC" => Ok(Self::ReducedRelativeClause),
            "UCP" => Ok(Self::UnlikeCoordinatedPhrase),
            "WHADJP" => Ok(Self::WhAdjectivePhrase),
            _ => Err(tag),
        }
    }
}
