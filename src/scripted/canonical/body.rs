//! The body of a request, compared as JSON when it is JSON.
//!
//! Its `geoQ` (NGSI-LD clause 5.2.13) is read and written again, so `coordinates` compares the same as a JSON array
//! or as the string holding one that Table 5.2.13-1 also admits. A member the binding implies, such as the `id` of
//! the document the path names, matches whether a received body writes it or leaves it out.

use crate::{query::geoquery::GeoQuery, scripted::Strictness};
use bytes::Bytes;
use jstrict::{Object, UnorderedPartialEq, Value as Json};
use std::{borrow::Cow, str};

/// The member of a subscription, a subscription fragment or a query that holds a geoquery.
const GEO_QUERY: &str = "geoQ";

/// The body of a request: the JSON it holds, or its bytes when it is not JSON.
#[derive(Debug, Clone)]
pub(super) enum Body {
    /// A body that parses as JSON.
    Json(Json),
    /// Any other body, the empty one included.
    Raw(Bytes),
}

impl Body {
    /// Reads `body`.
    pub(super) fn read(body: &Bytes) -> Body {
        match str::from_utf8(body).ok().and_then(|text| text.parse::<Json>().ok()) {
            Some(json) => Body::Json(with_geo_query_written_again(json)),
            // The form outlives the request; the body is shared bytes, so its copy is a reference count.
            None => Body::Raw(body.clone()),
        }
    }

    /// Whether `received` matches this body, the body of an expectation, as closely as `strictness` asks: equal, or,
    /// when partial, a JSON subset of it. JSON values are compared without regard to the order of object members. A
    /// member of `implied`, which the binding implies, is compared only when `received` writes it.
    pub(super) fn is_matched_by(&self, received: &Body, strictness: Strictness, implied: &[&str]) -> bool {
        match (self, received) {
            (Body::Json(expected), Body::Json(received)) => {
                let expected = without_left_out(expected, received, implied);
                match strictness {
                    Strictness::Partial => is_subset(&expected, received),
                    Strictness::Exact => expected.unordered_eq(received),
                }
            }
            (Body::Raw(expected), Body::Raw(received)) => expected == received,
            (Body::Json(_), Body::Raw(_)) | (Body::Raw(_), Body::Json(_)) => false,
        }
    }
}

/// `json` with its `geoQ` read as a geoquery and written again, in canonical form; as it is when it holds none, or one
/// that is not a geoquery.
fn with_geo_query_written_again(mut json: Json) -> Json {
    if let Some(object) = json.as_object_mut()
        && let Ok(Some(member)) = object.get_unique_mut(GEO_QUERY)
        // The reader takes the value it reads; a value it refuses stays as it was received.
        && let Ok(query) = GeoQuery::from_json(member.clone())
    {
        *member = query.to_json();
    }
    json
}

/// `expected` without the members of `implied` that `received` leaves out.
fn without_left_out<'e>(expected: &'e Json, received: &Json, implied: &[&str]) -> Cow<'e, Json> {
    let (Some(expected_object), Some(received_object)) = (expected.as_object(), received.as_object()) else {
        return Cow::Borrowed(expected);
    };
    let left_out = |key: &str| implied.contains(&key) && matches!(received_object.get_unique(key), Ok(None));
    if !expected_object.iter().any(|entry| left_out(entry.key.as_str())) {
        return Cow::Borrowed(expected);
    }
    let mut kept = Object::new();
    for entry in expected_object.iter().filter(|entry| !left_out(entry.key.as_str())) {
        // The expected body stays whole for the next request it is compared with, so the members kept are copied.
        kept.push_entry(entry.clone());
    }
    Cow::Owned(Json::Object(kept))
}

/// Whether `expected` is a JSON subset of `received`: an object holds every member of the expected object, each
/// written once with a value of which the expected value is a subset; arrays and every other value are equal.
fn is_subset(expected: &Json, received: &Json) -> bool {
    match expected.as_object().zip(received.as_object()) {
        Some((expected, received)) => expected.iter().all(|entry| {
            received
                .get_unique(entry.key.as_str())
                .ok()
                .flatten()
                .is_some_and(|value| is_subset(&entry.value, value))
        }),
        None => expected.unordered_eq(received),
    }
}

#[cfg(test)]
mod tests {
    use crate::scripted::{Strictness, canonical::body::Body};
    use bytes::Bytes;

    /// Whether the received body `received` matches the expected `expected` as closely as `strictness` asks.
    fn matches(expected: &'static str, received: &'static str, strictness: Strictness) -> bool {
        matches_implying(expected, received, strictness, &[])
    }

    /// Whether the received body `received` matches the expected `expected`, whose binding implies the members
    /// `implied`, as closely as `strictness` asks.
    fn matches_implying(expected: &'static str, received: &'static str, strictness: Strictness, implied: &[&str]) -> bool {
        Body::read(&Bytes::from_static(expected.as_bytes())).is_matched_by(&Body::read(&Bytes::from_static(received.as_bytes())), strictness, implied)
    }

    #[test]
    fn an_object_is_a_subset_of_one_holding_more_members() {
        let expected = r#"{"speed":{"type":"Property","value":80}}"#;
        let received = r#"{"brand":{"type":"Property","value":"Mercedes"},"speed":{"value":80,"type":"Property","observedAt":"2024-05-01T10:00:00Z"}}"#;
        assert!(matches(expected, received, Strictness::Partial));
        assert!(!matches(expected, received, Strictness::Exact));
    }

    #[test]
    fn a_member_with_another_value_is_no_subset() {
        assert!(!matches(r#"{"speed":80}"#, r#"{"speed":81}"#, Strictness::Partial));
        assert!(!matches(r#"{"speed":80}"#, r#"{"brand":"Mercedes"}"#, Strictness::Partial));
    }

    #[test]
    fn arrays_are_equal_or_no_subset() {
        assert!(matches(r#"[{"id":"a"},{"id":"b"}]"#, r#"[{"id":"a"},{"id":"b"}]"#, Strictness::Partial));
        assert!(!matches(r#"[{"id":"a"}]"#, r#"[{"id":"a"},{"id":"b"}]"#, Strictness::Partial));
        assert!(!matches(r#"[{"id":"a"},{"id":"b"}]"#, r#"[{"id":"b"},{"id":"a"}]"#, Strictness::Partial));
        assert!(!matches(r#"{"ids":["a"]}"#, r#"{"ids":["a","b"]}"#, Strictness::Partial));
    }

    #[test]
    fn a_number_is_compared_as_written() {
        assert!(!matches(r#"{"speed":80}"#, r#"{"speed":80.0}"#, Strictness::Partial));
        assert!(matches(r#"{"speed":80.0}"#, r#"{"speed":80.0}"#, Strictness::Exact));
    }

    #[test]
    fn member_order_does_not_matter() {
        assert!(matches(r#"{"a":1,"b":2}"#, r#"{"b":2,"a":1}"#, Strictness::Exact));
    }

    #[test]
    fn a_member_written_twice_matches_nothing() {
        assert!(!matches(r#"{"a":1}"#, r#"{"a":1,"a":1}"#, Strictness::Partial));
    }

    #[test]
    fn an_implied_member_matches_whether_written_or_left_out() {
        let expected = r#"{"id":"urn:ngsi-ld:Subscription:s1","type":"Subscription","description":"narrowed"}"#;
        let implied = ["id", "type"];
        assert!(matches_implying(expected, r#"{"description":"narrowed"}"#, Strictness::Partial, &implied));
        assert!(matches_implying(expected, r#"{"description":"narrowed"}"#, Strictness::Exact, &implied));
        assert!(matches_implying(
            expected,
            r#"{"type":"Subscription","description":"narrowed","throttling":5}"#,
            Strictness::Partial,
            &implied
        ));
        assert!(!matches_implying(expected, r#"{"description":"narrowed"}"#, Strictness::Partial, &[]));
    }

    #[test]
    fn an_implied_member_written_with_another_value_does_not_match() {
        let expected = r#"{"id":"urn:ngsi-ld:Subscription:s1","type":"Subscription","description":"narrowed"}"#;
        let implied = ["id", "type"];
        assert!(!matches_implying(
            expected,
            r#"{"id":"urn:ngsi-ld:Subscription:s2","description":"narrowed"}"#,
            Strictness::Partial,
            &implied
        ));
        assert!(!matches_implying(
            expected,
            r#"{"type":"Other","description":"narrowed"}"#,
            Strictness::Partial,
            &implied
        ));
        assert!(!matches_implying(expected, r#"{"type":"Subscription"}"#, Strictness::Partial, &implied));
    }

    #[test]
    fn geoquery_coordinates_match_as_an_array_or_as_the_string_holding_it() {
        let as_array = r#"{"geoQ":{"georel":"intersects","geometry":"Point","coordinates":[10.08,50.03],"geoproperty":"location"}}"#;
        let as_string = r#"{"geoQ":{"georel":"intersects","geometry":"Point","coordinates":"[10.08,50.03]","geoproperty":"location"}}"#;
        assert!(matches(as_array, as_string, Strictness::Exact));
        assert!(matches(as_string, as_array, Strictness::Partial));
        assert!(!matches(
            as_array,
            r#"{"geoQ":{"georel":"intersects","geometry":"Point","coordinates":"[10.08,50.04]"}}"#,
            Strictness::Partial
        ));
    }

    #[test]
    fn a_geo_q_that_is_no_geoquery_is_compared_as_written() {
        assert!(matches(r#"{"geoQ":"near"}"#, r#"{"geoQ":"near"}"#, Strictness::Exact));
        assert!(!matches(r#"{"geoQ":{"georel":"within"}}"#, r#"{"geoQ":{"georel":"near"}}"#, Strictness::Exact));
    }

    #[test]
    fn a_body_that_is_not_json_is_compared_as_bytes() {
        assert!(matches("speed is 80", "speed is 80", Strictness::Exact));
        assert!(!matches(r#"{"speed":80}"#, "speed is 80", Strictness::Partial));
        assert!(matches("", "", Strictness::Exact));
        assert!(!matches("", r#"{"speed":80}"#, Strictness::Partial));
    }
}
