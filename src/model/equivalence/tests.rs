//! The spellings equivalence forgives and the differences it keeps: numbers, timestamps and values, raw JSON,
//! geometries, attributes and documents, one module per concern, and the readers they share.

use crate::model::{Entity, Equivalent, Lossless, Output};

/// Reads an entity a broker returns in normalized form.
fn answer(text: &str) -> Entity<Output> {
    Entity::<Output>::parse(text, Lossless::Normalized).unwrap()
}

/// Whether the entities two normalized documents write are equivalent, checked both ways, after checking that each is
/// equivalent to itself.
fn equivalent_answers(text: &str, other: &str) -> bool {
    let (entity, other) = (answer(text), answer(other));
    assert!(entity.equivalent(&entity.clone()), "{entity:?} is not equivalent to itself");
    assert!(other.equivalent(&other.clone()), "{other:?} is not equivalent to itself");
    let forth = entity.equivalent(&other);
    assert_eq!(forth, other.equivalent(&entity), "equivalence is not symmetric for\n{text}\n{other:?}");
    forth
}

/// An entity of id `urn:ngsi-ld:Vehicle:A4567` and type `Vehicle` with the members `members` writes.
fn vehicle(members: &str) -> String {
    format!(r#"{{"id": "urn:ngsi-ld:Vehicle:A4567", "type": "Vehicle", {members}}}"#)
}

mod attributes;
mod documents;
mod geometry;
mod json;
mod numbers;
mod values;
