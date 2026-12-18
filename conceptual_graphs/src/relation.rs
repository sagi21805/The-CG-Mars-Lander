use std::fmt;

use crate::ConceptId;

/// The relation enum as written, its kind enum, and the methods that
/// handle every variant the same way, so a new relation needs only its
/// variant.
///
/// The kind has a variant per relation and no concepts.
///
/// - `from_name`, the kind with a name, such as `Agent`.
/// - `name`, the variant's name.
/// - `field_names`, the names of its fields, in field order.
/// - `arity`, the number of concepts it joins.
/// - `join`, the relation that joins some concepts.
///
/// The relation gets `kind`, `name` and `field_names` through its kind,
/// plus these.
///
/// - `arguments`, the concepts it joins, in field order.
/// - `map`, the same relation with a function applied to each concept.
/// - `try_map`, the same with a function that may fail.
macro_rules! relation_enum {
    (
        $(#[$meta:meta])*
        pub enum $relation:ident<C = $concept:ty> {
            $(
                $(#[$variant_meta:meta])*
                $variant:ident { $($field:ident: C),+ $(,)? }
            ),+ $(,)?
        }
        $(#[$kind_meta:meta])*
        kind $kind:ident
    ) => {
        $(#[$meta])*
        pub enum $relation<C = $concept> {
            $(
                $(#[$variant_meta])*
                $variant { $($field: C),+ },
            )+
        }

        $(#[$kind_meta])*
        pub enum $kind {
            $(
                #[doc = concat!(
                    "[`", stringify!($relation), "::",
                    stringify!($variant), "`].",
                )]
                $variant,
            )+
        }

        impl $kind {
            /// The kind named `name`, such as `Agent`.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($variant) => Some(Self::$variant),)+
                    _ => None,
                }
            }

            /// The relation's name, such as `Agent`.
            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)+
                }
            }

            /// The names of the relation's fields, in field order.
            pub fn field_names(self) -> &'static [&'static str] {
                match self {
                    $(Self::$variant => &[$(stringify!($field)),+],)+
                }
            }

            /// The number of concepts the relation joins.
            pub fn arity(self) -> usize { self.field_names().len() }

            /// The relation that joins `concepts`, in field order.
            ///
            /// # Panics
            ///
            /// When there are fewer than [`Self::arity`] concepts.
            pub fn join<C>(
                self,
                concepts: impl IntoIterator<Item = C>,
            ) -> $relation<C> {
                let mut concepts = concepts.into_iter();
                let mut next = || {
                    concepts.next().expect("the caller checked the arity")
                };
                // Rust evaluates struct fields in written order.
                match self {
                    $(Self::$variant => $relation::$variant {
                        $($field: next()),+
                    },)+
                }
            }
        }

        impl<C> $relation<C> {
            /// Which relation this is.
            pub fn kind(&self) -> $kind {
                match self {
                    $(Self::$variant { .. } => $kind::$variant,)+
                }
            }

            /// The relation's name, such as `Agent`.
            pub fn name(&self) -> &'static str { self.kind().name() }

            /// The names of the relation's fields, in field order.
            fn field_names(&self) -> &'static [&'static str] {
                self.kind().field_names()
            }

            /// The concepts the relation joins, in field order.
            pub fn arguments(&self) -> Vec<&C> {
                match self {
                    $(
                        Self::$variant { $($field),+ } => {
                            vec![$($field),+]
                        }
                    )+
                }
            }

            /// The same relation with `f` applied to each concept, in
            /// field order.
            ///
            /// `Agent { actor: girl, action: eats } -> Agent { actor: C0,
            /// action: C1 }`
            pub fn map<D>(self, mut f: impl FnMut(C) -> D) -> $relation<D> {
                match self {
                    $(
                        Self::$variant { $($field),+ } => $relation::$variant {
                            $($field: f($field)),+
                        },
                    )+
                }
            }

            /// The same relation with `f` applied to each concept, in
            /// field order, or the first error `f` returns.
            pub fn try_map<D, E>(
                self,
                mut f: impl FnMut(C) -> Result<D, E>,
            ) -> Result<$relation<D>, E> {
                Ok(match self {
                    $(
                        Self::$variant { $($field),+ } => $relation::$variant {
                            $($field: f($field)?),+
                        },
                    )+
                })
            }
        }
    };
}

relation_enum! {
    /// A relation between concepts, from Fuchs's set (`theory.pdf`,
    /// Appendix B, §5.1 and chapter 6). A graph stores it with
    /// [`ConceptId`]s, and rules build it with the concepts themselves.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum ConceptualRelation<C = ConceptId> {
        /// Sowa's AGNT, as in "the girl eats".
        Agent { actor: C, action: C },
        /// Sowa's OBJ, as in "eats pie".
        Object { action: C, object: C },
        /// Sowa's MANR, as in "eats fast".
        Manner { action: C, manner: C },
        /// Fuchs's `prepositional`, as in "invested in Hungary".
        Prepositional { head: C, preposition: C, object: C },
        /// Fuchs's `SVO`, an agent and an object in one tuple, as in "the
        /// girl eats pie".
        Svo { subject: C, verb: C, object: C },
        /// Fuchs's `sub-SVO`, the same for a clause inside the sentence,
        /// as in "a business that would establish ATMs".
        SubSvo { subject: C, verb: C, object: C },
        /// Fuchs's `possessive`, as in "Hungary's business".
        Possessive { possessor: C, possessed: C },
        /// Fuchs's `purpose`, as in "invested to establish ATMs".
        Purpose { base_verb: C, purpose_verb: C, purpose_object: C },
        /// Sowa's ATTR, as in "a big dog".
        Attribute { entity: C, attribute: C },
        /// Fuchs's `OO`, the object of an object, as in "was the owner of
        /// Fox".
        ObjectOfObject { object: C, object_of_object: C },
    }
    /// Which relation, without its concepts, as a rule names it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    kind RelationKind
}

impl<C: Copy> ConceptualRelation<C> {
    /// The agent and the object that an `Svo` or a `SubSvo` folds into one
    /// tuple (`theory.pdf`, §4.4 step 6 and §5.1).
    ///
    /// `Svo(girl, eats, pie) -> [Agent(girl, eats), Object(eats, pie)]`
    pub(crate) fn agent_and_object(&self) -> Option<[Self; 2]> {
        let (Self::Svo {
            subject,
            verb,
            object,
        }
        | Self::SubSvo {
            subject,
            verb,
            object,
        }) = *self
        else {
            return None;
        };
        Some([
            Self::Agent {
                actor: subject,
                action: verb,
            },
            Self::Object {
                action: verb,
                object,
            },
        ])
    }
}

/// A struct, such as `Agent { actor: girl, action: eats }`. `{:#}` puts
/// each field on its own line.
impl<C: fmt::Display> fmt::Display for ConceptualRelation<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut printed = f.debug_struct(self.name());
        for (field, concept) in
            self.field_names().iter().zip(self.arguments())
        {
            printed.field(field, &format_args!("{concept}"));
        }
        printed.finish()
    }
}
