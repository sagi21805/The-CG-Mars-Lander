//! The tags of the Penn Treebank (Marcus et al. 1993, Tables 2 and 3),
//! and the later ones that stanza's English model prints.

/// The part of speech of a word (Table 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PosTag {
    /// Coordinating conjunction
    CC,
    /// Cardinal number
    CD,
    /// Determiner
    DT,
    /// Existential *there*
    EX,
    /// Foreign word
    FW,
    /// Preposition or subordinating conjunction
    IN,
    /// Adjective
    JJ,
    /// Adjective, comparative
    JJR,
    /// Adjective, superlative
    JJS,
    /// List item marker
    LS,
    /// Modal
    MD,
    /// Noun, singular or mass
    NN,
    /// Noun, plural
    NNS,
    /// Proper noun, singular
    NNP,
    /// Proper noun, plural
    NNPS,
    /// Predeterminer
    PDT,
    /// Possessive ending
    POS,
    /// Personal pronoun
    PRP,
    /// Possessive pronoun, `PRP$`, which the paper writes `PP$`
    PRPS,
    /// Adverb
    RB,
    /// Adverb, comparative
    RBR,
    /// Adverb, superlative
    RBS,
    /// Particle
    RP,
    /// Symbol, mathematical or scientific
    SYM,
    /// *to*
    TO,
    /// Interjection
    UH,
    /// Verb, base form
    VB,
    /// Verb, past tense
    VBD,
    /// Verb, gerund or present participle
    VBG,
    /// Verb, past participle
    VBN,
    /// Verb, non-3rd person singular present
    VBP,
    /// Verb, 3rd person singular present
    VBZ,
    /// *wh*-determiner
    WDT,
    /// *wh*-pronoun
    WP,
    /// Possessive *wh*-pronoun, `WP$`
    WPS,
    /// *wh*-adverb
    WRB,
    /// Pound sign, `#`
    Pound,
    /// Dollar sign, `$`
    Dollar,
    /// Sentence-final punctuation, `.`
    Final,
    /// Comma, `,`
    Comma,
    /// Colon or semicolon, `:`
    Colon,
    /// Left bracket character, `-LRB-`, which stanza prints for `(`
    LRB,
    /// Right bracket character, `-RRB-`, which stanza prints for `)`
    RRB,
    /// Straight double quote, `"`
    DoubleQuote,
    /// Left open single quote, `` ` ``
    OpenSingleQuote,
    /// Left open double quote, ``` `` ```
    OpenDoubleQuote,
    /// Right close single quote, `'`
    CloseSingleQuote,
    /// Right close double quote, `''`
    CloseDoubleQuote,
    // Not in the paper. Stanza's English model is trained on later Penn
    // data, which has them.
    /// Hyphen
    HYPH,
    /// Punctuation that doesn't end a sentence
    NFP,
    /// Address, such as an e-mail address or a URL
    ADD,
    /// Affix
    AFX,
    /// Unknown
    XX,
    /// Goes with, a piece of a word split by a typo
    GW,
}

/// The category of a phrase (Table 3). No phrase tag is also a
/// [`PosTag`], so the tag alone says whether a node is a phrase or a
/// word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PhraseTag {
    /// Adjective phrase
    ADJP,
    /// Adverb phrase
    ADVP,
    /// Noun phrase
    NP,
    /// Prepositional phrase
    PP,
    /// Simple declarative clause
    S,
    /// Clause introduced by a subordinating conjunction or 0
    SBAR,
    /// Direct question introduced by a *wh*-word or *wh*-phrase
    SBARQ,
    /// Declarative sentence with subject-aux inversion
    SINV,
    /// Subconstituent of `SBARQ` excluding the *wh*-word or *wh*-phrase
    SQ,
    /// Verb phrase
    VP,
    /// *wh*-adverb phrase
    WHADVP,
    /// *wh*-noun phrase
    WHNP,
    /// *wh*-prepositional phrase
    WHPP,
    /// Constituent of unknown or uncertain category
    X,
    // Not in the paper. Stanza puts `ROOT` around every tree, and the
    // rest are the later Penn labels.
    /// The root of every tree
    ROOT,
    /// Conjunction phrase
    CONJP,
    /// Fragment
    FRAG,
    /// Interjection
    INTJ,
    /// List marker
    LST,
    /// Not a constituent
    NAC,
    /// Head of a complex noun phrase
    NX,
    /// Parenthetical
    PRN,
    /// Particle
    PRT,
    /// Quantifier phrase
    QP,
    /// Reduced relative clause
    RRC,
    /// Unlike coordinated phrase
    UCP,
    /// *wh*-adjective phrase
    WHADJP,
    /// Nominal modifier inside a noun phrase, as stanza prints
    /// `(NML (VBN stored) (HYPH -) (NN program))`
    NML,
}

/// A part of speech by its text. The error gives the text back.
impl<'a> TryFrom<&'a str> for PosTag {
    type Error = &'a str;

    fn try_from(tag: &'a str) -> Result<Self, &'a str> {
        match tag {
            "CC" => Ok(Self::CC),
            "CD" => Ok(Self::CD),
            "DT" => Ok(Self::DT),
            "EX" => Ok(Self::EX),
            "FW" => Ok(Self::FW),
            "IN" => Ok(Self::IN),
            "JJ" => Ok(Self::JJ),
            "JJR" => Ok(Self::JJR),
            "JJS" => Ok(Self::JJS),
            "LS" => Ok(Self::LS),
            "MD" => Ok(Self::MD),
            "NN" => Ok(Self::NN),
            "NNS" => Ok(Self::NNS),
            "NNP" => Ok(Self::NNP),
            "NNPS" => Ok(Self::NNPS),
            "PDT" => Ok(Self::PDT),
            "POS" => Ok(Self::POS),
            "PRP" => Ok(Self::PRP),
            // Footnote 7 renamed `PP` to `PRP`, and the samples kept
            // `PP$`.
            "PRP$" | "PP$" => Ok(Self::PRPS),
            "RB" => Ok(Self::RB),
            "RBR" => Ok(Self::RBR),
            "RBS" => Ok(Self::RBS),
            "RP" => Ok(Self::RP),
            "SYM" => Ok(Self::SYM),
            "TO" => Ok(Self::TO),
            "UH" => Ok(Self::UH),
            "VB" => Ok(Self::VB),
            "VBD" => Ok(Self::VBD),
            "VBG" => Ok(Self::VBG),
            "VBN" => Ok(Self::VBN),
            "VBP" => Ok(Self::VBP),
            "VBZ" => Ok(Self::VBZ),
            "WDT" => Ok(Self::WDT),
            "WP" => Ok(Self::WP),
            "WP$" => Ok(Self::WPS),
            "WRB" => Ok(Self::WRB),
            "#" => Ok(Self::Pound),
            "$" => Ok(Self::Dollar),
            "." => Ok(Self::Final),
            "," => Ok(Self::Comma),
            ":" => Ok(Self::Colon),
            "-LRB-" => Ok(Self::LRB),
            "-RRB-" => Ok(Self::RRB),
            "\"" => Ok(Self::DoubleQuote),
            "`" => Ok(Self::OpenSingleQuote),
            "``" => Ok(Self::OpenDoubleQuote),
            "'" => Ok(Self::CloseSingleQuote),
            "''" => Ok(Self::CloseDoubleQuote),
            "HYPH" => Ok(Self::HYPH),
            "NFP" => Ok(Self::NFP),
            "ADD" => Ok(Self::ADD),
            "AFX" => Ok(Self::AFX),
            "XX" => Ok(Self::XX),
            "GW" => Ok(Self::GW),
            _ => Err(tag),
        }
    }
}

/// A phrase category by its text. The error gives the text back.
impl<'a> TryFrom<&'a str> for PhraseTag {
    type Error = &'a str;

    fn try_from(tag: &'a str) -> Result<Self, &'a str> {
        match tag {
            "ADJP" => Ok(Self::ADJP),
            "ADVP" => Ok(Self::ADVP),
            "NP" => Ok(Self::NP),
            "PP" => Ok(Self::PP),
            "S" => Ok(Self::S),
            "SBAR" => Ok(Self::SBAR),
            "SBARQ" => Ok(Self::SBARQ),
            "SINV" => Ok(Self::SINV),
            "SQ" => Ok(Self::SQ),
            "VP" => Ok(Self::VP),
            "WHADVP" => Ok(Self::WHADVP),
            "WHNP" => Ok(Self::WHNP),
            "WHPP" => Ok(Self::WHPP),
            "X" => Ok(Self::X),
            "ROOT" => Ok(Self::ROOT),
            "CONJP" => Ok(Self::CONJP),
            "FRAG" => Ok(Self::FRAG),
            "INTJ" => Ok(Self::INTJ),
            "LST" => Ok(Self::LST),
            "NAC" => Ok(Self::NAC),
            "NX" => Ok(Self::NX),
            "PRN" => Ok(Self::PRN),
            "PRT" => Ok(Self::PRT),
            "QP" => Ok(Self::QP),
            "RRC" => Ok(Self::RRC),
            "UCP" => Ok(Self::UCP),
            "WHADJP" => Ok(Self::WHADJP),
            "NML" => Ok(Self::NML),
            _ => Err(tag),
        }
    }
}
