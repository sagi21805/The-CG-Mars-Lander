//! Integer newtypes that leave their top values unused, so an `Option`
//! of one, or an enum around one, needs no extra space for its tag. It
//! is the shape of `core::num::niche_types` in std.

/// `struct Name(u16 is 0..=0x7FFF);` declares a `Copy` newtype whose
/// value is always in the range, with `checked`, `get`, and the
/// comparison and `Debug` impls that a derive can't give a pattern type.
macro_rules! valid_range {
    ($(
        $(#[$meta:meta])*
        $vis:vis struct $name:ident($int:ident is $range:pat);
    )+) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy)]
        #[repr(transparent)]
        $vis struct $name(std::pat::pattern_type!($int is $range));

        impl $name {
            /// `value`, or `None` when it is outside the range.
            $vis fn checked(value: $int) -> Option<Self> {
                // `as` can't make a pattern type, so the range is
                // checked here and `transmute` only changes the type.
                if let $range = value {
                    // SAFETY: `value` is in the range, which is the
                    // pattern type's validity invariant.
                    Some(Self(unsafe {
                        std::mem::transmute::<
                            $int,
                            std::pat::pattern_type!($int is $range),
                        >(value)
                    }))
                } else {
                    None
                }
            }

            /// The integer.
            $vis fn get(self) -> $int {
                // SAFETY: a pattern type has its integer's layout, and
                // every value of it is a valid integer.
                unsafe { std::mem::transmute(self) }
            }
        }

        // Written by hand, because a derive would read the field, and a
        // pattern type has no comparison of its own.
        impl PartialEq for $name {
            fn eq(&self, other: &Self) -> bool { self.get() == other.get() }
        }

        impl Eq for $name {}

        impl PartialOrd for $name {
            fn partial_cmp(
                &self,
                other: &Self,
            ) -> Option<std::cmp::Ordering> {
                Some(self.cmp(other))
            }
        }

        impl Ord for $name {
            fn cmp(&self, other: &Self) -> std::cmp::Ordering {
                self.get().cmp(&other.get())
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(
                &self,
                f: &mut std::fmt::Formatter<'_>,
            ) -> std::fmt::Result {
                std::fmt::Debug::fmt(&self.get(), f)
            }
        }
    )+};
}

pub(crate) use valid_range;
