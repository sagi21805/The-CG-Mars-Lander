//! Whether one part of a graph is more general than another.

use conceptual_graphs::Concept;
use conceptual_graphs::ConceptualRelation::{
    self, Agent, Object, SubSvo, Svo,
};
use extend::ext;

/// The word that stands for any concept, as in the question "Dogs chase
/// something" (`theory.pdf`, §5.3).
const SOMETHING: &str = "something";

/// An order by how much is said, where the part that says less is more
/// general (`theory.pdf`, §3.1.8). It is separate from `Ord`, which only
/// sorts.
pub(crate) trait Generalizes {
    /// Whether `other` says at least what `self` says. Equal parts
    /// generalize each other.
    fn generalizes(&self, other: &Self) -> bool;
}

/// `something` -> `dogs` -> `big-dogs` -> `big-dogs|five`, from the most
/// general.
impl Generalizes for Concept<String> {
    fn generalizes(&self, other: &Self) -> bool {
        // Denying `invested` says more than denying `has invested`, so a
        // denied concept doesn't follow the order below.
        if self.context.negated || other.context.negated {
            return self == other;
        }
        self.is_something()
            || (self.counts_more_generally(other)
                && (self.names_more_generally(other)
                    || self.ontology_generalizes(other)))
    }
}

/// The same relation is compared concept by concept. An `Svo` also says
/// what its `Agent` and its `Object` say.
impl Generalizes for ConceptualRelation<&Concept<String>> {
    fn generalizes(&self, other: &Self) -> bool {
        match (*self, *other) {
            // "if an SVO(A, B, C) then AGNT(A, B) and OBJ(B, C)"
            // (`theory.pdf`, §5.1).
            (
                Agent { actor, action },
                Svo { subject, verb, .. } | SubSvo { subject, verb, .. },
            ) => actor.generalizes(subject) && action.generalizes(verb),
            (
                Object {
                    action,
                    object: acted_on,
                },
                Svo { verb, object, .. } | SubSvo { verb, object, .. },
            ) => action.generalizes(verb) && acted_on.generalizes(object),
            (general, specific) => {
                general.kind() == specific.kind()
                    && general
                        .arguments()
                        .into_iter()
                        .zip(specific.arguments())
                        .all(|(general, specific)| {
                            general.generalizes(specific)
                        })
            }
        }
    }
}

/// The ways a concept can be more general than another, `other`.
#[ext]
impl Concept<String> {
    /// Whether the concept stands for any other.
    fn is_something(&self) -> bool {
        self.words == [SOMETHING] && self.context.quantity.is_empty()
    }

    /// Whether the concept has no quantity, or the same one.
    fn counts_more_generally(&self, other: &Self) -> bool {
        self.context.quantity.is_empty()
            || self.context.quantity == other.context.quantity
    }

    /// Whether both end with the same word, and `other` has all of the
    /// concept's words in the same order.
    ///
    /// `Fund` -> `American-Enterprise-Fund`
    fn names_more_generally(&self, other: &Self) -> bool {
        let mut rest = other.words.iter();
        self.words.last() == other.words.last()
            && self.words.iter().all(|word| rest.any(|next| next == word))
    }

    /// Whether an ontology puts the concept above `other`, as `animal` is
    /// above `dog`. It must then also put it above every concept that
    /// `other` generalizes, such as `big-dog`.
    // TODO: There is no ontology yet, so it puts nothing above anything.
    fn ontology_generalizes(&self, _other: &Self) -> bool { false }
}
