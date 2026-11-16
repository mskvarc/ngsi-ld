//! The changes of a fragment member.

use crate::model::{
    MemberChange,
    member_change::{NullShape, read_change},
};
use jstrict::Value as Json;
use pretty_assertions::assert_eq;
use std::convert::Infallible;

/// `"urn:ngsi-ld:null"`.
fn bare_null() -> Json {
    Json::from("urn:ngsi-ld:null")
}

/// An array holding `items`.
fn array(items: impl IntoIterator<Item = Json>) -> Json {
    Json::Array(items.into_iter().collect())
}

/// The change `json` makes to a member whose NGSI-LD Null takes `shape`, any other value kept as it is.
fn change(json: Json, shape: NullShape) -> MemberChange<Json> {
    let Ok(change) = read_change(json, shape, Ok::<_, Infallible>);
    change
}

#[test]
fn mc_01_a_set_member_lends_its_value_and_a_deleted_one_is_a_delete() {
    assert_eq!(MemberChange::Set(5).as_ref(), MemberChange::Set(&5));
    assert!(MemberChange::<u8>::Delete.is_delete());
    assert!(MemberChange::Set(5).is_set());
    assert_eq!(MemberChange::Set(5).map(|value| value * 2), MemberChange::Set(10));
    assert_eq!(MemberChange::<u8>::Delete.map(|value| value * 2), MemberChange::Delete);
}

#[test]
fn mc_01_a_deleted_member_is_written_as_the_ngsi_ld_null() {
    assert_eq!(MemberChange::<u8>::Delete.write(NullShape::Bare, |_| None), Some(bare_null()));
    assert_eq!(
        MemberChange::Set(5).write(NullShape::Bare, |value| Some(Json::from(*value))),
        Some(Json::from(5))
    );
    assert_eq!(MemberChange::Set(5).write(NullShape::Bare, |_| None), None);
}

/// Clause 4.5.0: where an array is required, the NGSI-LD Null is an array holding the single URI.
#[test]
fn mc_02_a_deleted_array_member_is_written_as_the_array_null() {
    assert_eq!(MemberChange::<u8>::Delete.write(NullShape::List, |_| None), Some(array([bare_null()])));
    assert_eq!(
        MemberChange::Set(5).write(NullShape::List, |value| Some(Json::from(*value))),
        Some(Json::from(5))
    );
}

#[test]
fn mc_02_the_bare_null_deletes_a_member_that_takes_a_string_and_the_array_is_a_value() {
    assert_eq!(change(bare_null(), NullShape::Bare), MemberChange::Delete);
    assert_eq!(change(array([bare_null()]), NullShape::Bare), MemberChange::Set(array([bare_null()])));
    assert_eq!(change(Json::from("speed"), NullShape::Bare), MemberChange::Set(Json::from("speed")));
}

#[test]
fn mc_02_the_array_null_deletes_an_array_member_and_the_bare_uri_is_left_to_its_reader() {
    assert_eq!(change(array([bare_null()]), NullShape::List), MemberChange::Delete);
    assert_eq!(change(bare_null(), NullShape::List), MemberChange::Set(bare_null()));
    assert_eq!(
        change(array([bare_null(), Json::from("speed")]), NullShape::List),
        MemberChange::Set(array([bare_null(), Json::from("speed")]))
    );
    assert_eq!(change(array([]), NullShape::List), MemberChange::Set(array([])));
}
