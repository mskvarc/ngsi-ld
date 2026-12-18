//! The equivalence of raw JSON.

use crate::model::{Equivalent, RawJson, equivalence::number::same_number, nesting::grow};
use jstrict::Value as Json;

/// Two JSON values are equivalent when they are of the same kind and hold equivalent numbers, as [`Number`] compares
/// them: an array's items in order, an object's members by name, whatever their order (IETF RFC 8259 section 4). The
/// values of a name an object repeats compare in their order.
///
/// [`Number`]: crate::model::Number
///
/// ```
/// use ngsi_ld::model::{Equivalent, RawJson};
///
/// let written: RawJson = r#"{"paid": 4.50, "currency": "EUR"}"#.parse()?;
/// let answered: RawJson = r#"{"currency": "EUR", "paid": 4.5}"#.parse()?;
/// assert_ne!(written, answered);
/// assert!(written.equivalent(&answered));
/// # Ok::<(), anyhow::Error>(())
/// ```
impl Equivalent for RawJson {
    fn equivalent(&self, other: &Self) -> bool {
        same_json(self.as_json(), other.as_json())
    }
}

/// Whether two JSON trees are equivalent, each level on a stack that grows with the depth.
fn same_json(json: &Json, other: &Json) -> bool {
    grow(|| match (json, other) {
        (Json::Null, Json::Null) => true,
        (Json::Boolean(boolean), Json::Boolean(other)) => boolean == other,
        (Json::Number(number), Json::Number(other)) => same_number(number.as_str(), other.as_str()),
        (Json::String(text), Json::String(other)) => text == other,
        (Json::Array(items), Json::Array(others)) => items.len() == others.len() && items.iter().zip(others).all(|(item, other)| same_json(item, other)),
        // The values of a repeated name are compared once, at its first member, so the walk takes time proportional
        // to the size of the objects.
        (Json::Object(members), Json::Object(others)) => {
            members.len() == others.len()
                && members
                    .iter()
                    .enumerate()
                    .all(|(at, entry)| members.index_of(&entry.key) != Some(at) || same_values(members.get(&entry.key), others.get(&entry.key)))
        }
        (
            Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_),
            Json::Null | Json::Boolean(_) | Json::Number(_) | Json::String(_) | Json::Array(_) | Json::Object(_),
        ) => false,
    })
}

/// Whether the values one name has in two objects are as many and equivalent in order.
fn same_values<'a>(mut values: impl Iterator<Item = &'a Json>, mut others: impl Iterator<Item = &'a Json>) -> bool {
    values.all(|value| others.next().is_some_and(|other| same_json(value, other))) && others.next().is_none()
}
