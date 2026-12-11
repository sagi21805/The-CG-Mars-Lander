//! `macro_rules!` that other modules use, so `lib.rs` declares this module
//! first.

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
/// - `as_ref`, the same relation borrowing its concepts.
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

            /// The same relation, borrowing its concepts.
            pub fn as_ref(&self) -> $relation<&C> {
                match self {
                    $(
                        Self::$variant { $($field),+ } => $relation::$variant {
                            $($field),+
                        },
                    )+
                }
            }
        }
    };
}
