//! The equivalence of members written as one value or as an array of values that is a set.

use crate::model::{Entity, EntityId, EntityTypeName, Equivalent, OneOrMany, Output, Projected, Scope, VocabTerm, equivalence::same_set};

/// Implements [`Equivalent`] for the [`OneOrMany`] of values a set compares by equality, in time proportional to its
/// length.
macro_rules! equivalent_as_set {
    ($($ty:ty),+) => {$(
        /// Equivalent when both hold the same values: one value is equivalent to an array that holds only it, and the
        /// order of an array does not count.
        impl Equivalent for OneOrMany<$ty> {
            fn equivalent(&self, other: &Self) -> bool {
                same_set(self.as_slice(), other.as_slice())
            }
        }
    )+};
}

equivalent_as_set!(EntityId, EntityTypeName, Scope, VocabTerm);

/// The linked entities of a Relationship (clause 4.5.23.2) are equivalent when each of either is equivalent to one of
/// the other, whatever their order, as the objects they stand for are.
// A projection may drop the `id` of a linked entity, so the entities hold no key to pair them by: when they are not
// equivalent in order, each is compared with every other.
impl Equivalent for OneOrMany<Entity<Output, Projected>> {
    fn equivalent(&self, other: &Self) -> bool {
        let (entities, others) = (self.as_slice(), other.as_slice());
        entities.equivalent(others) || (covers(entities, others) && covers(others, entities))
    }
}

/// Whether every entity of `entities` is equivalent to one of `others`.
fn covers(entities: &[Entity<Output, Projected>], others: &[Entity<Output, Projected>]) -> bool {
    entities.iter().all(|entity| others.iter().any(|other| entity.equivalent(other)))
}
