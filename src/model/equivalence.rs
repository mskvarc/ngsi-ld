//! The equivalence of documents: equality up to the spellings the specification reads as the same value.

use indexmap::IndexMap;
use std::{collections::HashSet, hash::Hash};

mod attribute;
mod entity;
mod geometry;
mod json;
mod kind;
mod language;
mod number;
mod one_or_many;
mod simplified;
mod value;

#[cfg(test)]
mod tests;

/// Equality up to the spellings the specification reads as the same value.
///
/// `==` compares documents as written, so that a document read and written back equals itself and keeps its spelling.
/// A broker may return what a client wrote in another spelling of the same value, which `==` tells apart; comparing
/// what a client wrote with what a broker returns, or two answers of a broker, takes this relation instead. Two values
/// are equivalent when they are equal but for:
///
/// - the lexical form of a number: an integer is equivalent to the same integer however it is written (`4`, `4.0`,
///   `0.4e1`), and a number with a fraction to every number that rounds to the same IEEE 754 double, since a broker
///   holds a number as an integer or as a floating-point number, depending on whether it has a non-zero fractional
///   part, and may lose the insignificant digits of the latter (clause 4.5.2.2);
/// - the fraction of the seconds of a [`DateTime`](crate::model::DateTime) or a [`Time`](crate::model::Time), which may
///   be left out or written with up to six digits (clause 4.6.3): two timestamps are equivalent when they are the same
///   instant, also as the lexical form of a typed value;
/// - the order of the members of a JSON object in [`RawJson`](crate::model::RawJson) (IETF RFC 8259 section 4);
/// - a member written as one value or as an array of values that is a set: an entity's `type` and `scope` and a
///   Relationship's `object`, which the specification makes unordered arrays (clauses 3.1 and 4.5.1), and the other
///   members written as one value or an array, which JSON-LD reads as a set (W3C JSON-LD 1.1 section 4.3): the
///   `objectType` of a Relationship, the `vocab` of a `VocabProperty`, the texts of one language in a
///   [`LanguageMap`](crate::model::LanguageMap), the `previous*` member of each, the types a digital signature seals
///   and the entities inline linked entity retrieval adds to a Relationship (clause 4.5.23.2). One value is equivalent
///   to an array that holds only it, and the order of the array does not count;
/// - the default instance of an attribute, written with no `datasetId` or with `"datasetId": "@none"`, which a response
///   never writes (clause 4.5.5).
///
/// Everything else compares as `==` does: names, identifiers and text, the items of an array, of a `valueList`
/// and of an `objectList` in order, the members of an object and the attributes of an entity by name, and the
/// instances of an attribute by `datasetId`, whatever their order. The output-only members of a response compare like
/// the others; [`Entity::into_input`](crate::model::Entity::into_input) drops them from an answer that is compared with
/// what a client sent.
///
/// ```
/// use iri_rs::iri;
/// use ngsi_ld::model::{Entity, Equivalent, Lossless, Output, Property};
///
/// let written = Entity::builder()
///     .id(iri!("urn:ngsi-ld:Vehicle:A4567"))
///     .entity_type("Vehicle")
///     .property(
///         "speed",
///         Property::builder(80).observed_at("2018-08-07T12:00:00.000Z".parse()?),
///     )
///     .build()?;
/// let answered = Entity::<Output>::parse(
///     concat!(
///         r#"{"id": "urn:ngsi-ld:Vehicle:A4567", "type": ["Vehicle"], "speed": "#,
///         r#"{"type": "Property", "value": 80.0, "observedAt": "2018-08-07T12:00:00Z","#,
///         r#" "createdAt": "2018-08-07T12:00:01Z"}}"#
///     ),
///     Lossless::Normalized,
/// )?
/// .into_input()?;
/// assert_ne!(answered, written);
/// assert!(answered.equivalent(&written));
/// # Ok::<(), anyhow::Error>(())
/// ```
pub trait Equivalent {
    /// Whether `self` and `other` are the same up to spelling.
    fn equivalent(&self, other: &Self) -> bool;
}

impl<T: Equivalent + ?Sized> Equivalent for &T {
    fn equivalent(&self, other: &Self) -> bool {
        (**self).equivalent(*other)
    }
}

impl<T: Equivalent + ?Sized> Equivalent for Box<T> {
    fn equivalent(&self, other: &Self) -> bool {
        (**self).equivalent(other)
    }
}

/// Two absent values are equivalent, and an absent value is equivalent to no present one.
impl<T: Equivalent> Equivalent for Option<T> {
    fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (Some(value), Some(other)) => value.equivalent(other),
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        }
    }
}

/// The items are equivalent in order.
impl<T: Equivalent> Equivalent for [T] {
    fn equivalent(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().zip(other).all(|(item, other)| item.equivalent(other))
    }
}

/// The items are equivalent in order.
impl<T: Equivalent> Equivalent for Vec<T> {
    fn equivalent(&self, other: &Self) -> bool {
        self.as_slice().equivalent(other.as_slice())
    }
}

/// The output-only members of a request, which has none.
impl Equivalent for () {
    fn equivalent(&self, (): &Self) -> bool {
        true
    }
}

/// Whether two lists hold the same values, however many times and in whatever order each is written, in time
/// proportional to their length.
fn same_set<T: Hash + Eq>(values: &[T], others: &[T]) -> bool {
    values == others || values.iter().collect::<HashSet<_>>() == others.iter().collect::<HashSet<_>>()
}

/// Whether two maps hold the same keys with equivalent values, whatever their order.
fn same_entries<K: Hash + Eq, V: Equivalent>(entries: &IndexMap<K, V>, others: &IndexMap<K, V>) -> bool {
    entries.len() == others.len() && entries.iter().all(|(key, value)| others.get(key).is_some_and(|other| value.equivalent(other)))
}
